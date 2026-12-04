use crate::Error;
use crate::Result;
use crate::graph::Jeans;
use crate::graph::State;
use crate::graph::ids_revset;
use crate::init::created_id;
use crate::init::done_bookmark;
use crate::init::goal_bookmark;
use crate::jj::jj_allow_failure;
use crate::message::RESOLUTION_REVSET;
use crate::message::finished_message;
use crate::message::has_resolution_mark;
use crate::message::message;
use crate::message::with_resolution_mark;

impl Jeans {
    /// Inserts a task before BEFORE (default: the goal) and after each of
    /// AFTER (default: the finished work, or trunk when nothing is finished),
    /// and returns its change ID.
    pub(crate) fn add(
        &self,
        title: &str,
        body: Option<&str>,
        before: Option<&str>,
        after: &[String],
    ) -> Result<String> {
        self.locked(|| {
            if self.goal.is_none() {
                return Err(Error::msg(
                    "there's no goal to add to; run `jeans init` first",
                ));
            }
            let before = self.resolve(before.unwrap_or(&self.goal_revset))?;
            if self.done_ids()?.contains(&before) {
                return Err(Error::msg(format!(
                    "{before} is done; add follow-up work before a task that isn't"
                )));
            }
            self.guard_scope(&before, true)?;

            let after = if after.is_empty() {
                let finished =
                    self.log_ids(&format!("heads(parents({}) ~ ::trunk())", self.done_node))?;
                if finished.is_empty() {
                    vec!["trunk()".to_owned()]
                } else {
                    finished
                }
            } else {
                after
                    .iter()
                    .map(|rev| self.resolve(rev))
                    .collect::<Result<_>>()?
            };
            let message = message(title, body);
            let mut args = vec!["new", "--no-edit"];
            for parent in &after {
                args.extend(["-A", parent]);
            }
            args.extend(["-B", &before, "-m", &message]);
            let new = self.jj_in(&self.main, &args)?;
            created_id(&new.stderr, &self.main, self.snapshot)
        })
    }

    /// Replaces a task's description, keeping a resolution task marked.
    pub(crate) fn describe(&self, rev: &str, message: &str) -> Result<()> {
        self.locked(|| {
            let id = self.resolve(rev)?;
            self.guard_scope(&id, false)?;
            self.guard_no_claimed_above(&id)?;
            let old = self.jj(&["log", "--no-graph", "-r", &id, "-T", "description"])?;
            let message = if has_resolution_mark(&old) {
                with_resolution_mark(message)
            } else {
                message.to_owned()
            };
            // From a task's workspace, describing through it rebases and checks
            // out its working copy in the same operation, so it isn't left stale.
            let repo = match self.current_task()? {
                Some(task) => self.workspace_path(&task),
                None => self.main.clone(),
            };
            self.jj_in(&repo, &["describe", "-r", &id, "-m", &message])?;
            Ok(())
        })
    }

    /// Makes a ready task's workspace and returns its path.
    pub(crate) fn claim(&self, rev: &str) -> Result<String> {
        self.locked(|| {
            let id = self.resolve(rev)?;
            let state = self.state(&id)?;
            if state != State::Ready {
                return Err(Error::msg(format!("{id} is {}, not ready", state.name())));
            }
            let path = self.workspace_path(&id);
            self.jj(&[
                "workspace",
                "add",
                path.as_str(),
                "--name",
                &Self::workspace_name(&id),
                "-r",
                &id,
            ])?;
            Ok(path.into_string())
        })
    }

    /// Squashes a task's workspace in, puts MESSAGE above its spec, and
    /// moves it under the done node.
    pub(crate) fn done(&self, rev: &str, message: Option<&str>) -> Result<String> {
        let message = message.filter(|m| !m.trim().is_empty()).ok_or_else(|| {
            Error::msg("done needs -m MESSAGE, a commit message for the finished work")
        })?;
        self.finish(rev, |id| self.integrate_finished(id, message))
    }

    /// Squashes a task's workspace in and drops it, leaving the task undone.
    pub(crate) fn release(&self, rev: &str) -> Result<String> {
        self.finish(rev, |_| Ok(()))
    }

    fn integrate_finished(&self, id: &str, message: &str) -> Result<()> {
        let conflicted = self.tasks()?.into_iter().any(|t| t.id == id && t.conflict);
        if conflicted {
            return Err(Error::msg(format!(
                "{id} has conflicts; resolve them in its workspace first"
            )));
        }

        let goal_ids = self.log_ids(&self.goal_revset)?;
        let finishing_goal = self
            .goal
            .as_ref()
            .filter(|_| goal_ids.iter().any(|g| g == id));
        let spec = self.jj(&["log", "--no-graph", "-r", id, "-T", "description"])?;
        self.jj(&[
            "describe",
            "-r",
            id,
            "-m",
            &finished_message(message, &spec),
        ])?;

        let heads = self.log_ids(&format!(
            "heads(parents({}) ~ ::trunk() | {id})",
            self.done_node
        ))?;
        let superseded = self.superseded_resolutions(&heads, id)?;
        // -s, not -r: -r would drop the done node from the integration node above it.
        let mut rebase = vec!["rebase", "-s", &self.done_node];
        for head in heads.iter().filter(|h| !superseded.contains(h)) {
            rebase.extend(["-o", head]);
        }
        self.jj(&rebase)?;
        if !superseded.is_empty() {
            let mut abandon = vec!["abandon"];
            abandon.extend(superseded.iter().map(String::as_str));
            self.jj(&abandon)?;
        }

        let resolution = self.add_resolution_task()?;
        if let Some(resolution) = &resolution {
            eprintln!("the finished tasks conflict; added resolution task {resolution}");
        }
        if let Some(goal) = finishing_goal {
            // The goal takes the done node's place as a parent of the
            // integration node.
            let node = self.resolve(&self.done_node)?;
            self.jj(&[
                "bookmark",
                "delete",
                &goal_bookmark(goal),
                &done_bookmark(goal),
            ])?;
            self.jj(&["abandon", &node])?;
        }
        if resolution.is_none() {
            self.warn_integration_conflicts()?;
        }
        Ok(())
    }

    fn finish(&self, rev: &str, work: impl FnOnce(&str) -> Result<()>) -> Result<String> {
        self.locked(|| {
            let id = self.resolve(rev)?;
            let ws = self.workspace_path(&id);
            if !self.claimed()?.contains(&id) {
                return Err(Error::msg(format!("{id} isn't claimed")));
            }

            self.jj_in(&ws, &["workspace", "update-stale"])?;
            let wc_args = [
                "log",
                "--no-graph",
                "-r",
                "@",
                "-T",
                r#"empty ++ " " ++ conflict"#,
            ];
            let wc = self.jj_in(&ws, &wc_args)?;
            let (empty, conflict) = wc.stdout.split_once(' ').unwrap_or_default();
            if conflict == "true" {
                return Err(Error::msg(format!(
                    "the working copy in {ws} has conflicts; resolve them first"
                )));
            }
            if empty != "true" {
                self.jj_in(&ws, &["squash", "--from", "@", "--into", &id, "-u"])?;
            }

            work(&id)?;

            let name = Self::workspace_name(&id);
            let leftover = self.jj(&[
                "log",
                "--no-graph",
                "-r",
                &format!("{name}@"),
                "-T",
                "commit_id",
            ])?;
            self.jj(&["workspace", "forget", &name])?;
            let abandon = ["abandon", leftover.trim()];
            jj_allow_failure(Some(&self.main), self.snapshot, &abandon)?;
            match fs_err::remove_dir_all(&ws) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()), // cov-excl-line
                _ => {}
            }
            Ok(id)
        })
    }

    /// Rewriting a commit rebases everything above it, which strands the
    /// workspaces of claimed tasks that descend from it.
    fn guard_no_claimed_above(&self, id: &str) -> Result<()> {
        let claimed = self.claimed()?;
        let refs: Vec<&str> = claimed.iter().map(String::as_str).collect();
        let above = self.log_ids(&format!("{id}+:: & ({})", ids_revset(&refs)))?;
        if above.is_empty() {
            return Ok(());
        }
        Err(Error::msg(format!(
            "{id} has claimed tasks above it ({}); describing it would strand their workspaces",
            above.join(", ")
        )))
    }

    /// A claimed task's scope belongs to the developer on it, who runs jeans
    /// from inside its workspace. That developer in turn changes only its
    /// own subtree; work it finds elsewhere is the stakeholder's to add.
    fn guard_scope(&self, id: &str, own_subtree: bool) -> Result<()> {
        if let Some(current) = self.current_task()? {
            let allowed = if own_subtree {
                self.log_ids(&format!("::{current} & ({})", self.tasks_revset))?
            } else {
                vec![current.clone()]
            };
            if allowed.iter().any(|a| a == id) {
                return Ok(());
            }
            return Err(Error::msg(format!(
                "{id} is outside your task {current}; report it to the stakeholder instead"
            )));
        }
        if self.claimed()?.iter().any(|c| c == id) {
            return Err(Error::msg(format!(
                "{id} is claimed; only the developer in {} can change it",
                self.workspace_path(id)
            )));
        }
        Ok(())
    }

    /// A resolution task is redundant once another done task integrates all
    /// of its parents, and merging it with that task conflicts again even
    /// when both resolved the same way. Only one that feeds no other task
    /// counts; abandoning one that does would put the conflict back under the
    /// tasks it feeds. Only a commit jeans marked when it made it counts, since
    /// a finished goal under the done node has the same shape. Leave one a
    /// developer is still on until it finishes.
    fn superseded_resolutions(&self, heads: &[String], finishing: &str) -> Result<Vec<String>> {
        let resolutions = self.log_ids(&format!(
            "(({}) & {RESOLUTION_REVSET}) ~ ::{}",
            self.tasks_revset, self.goal_revset
        ))?;
        let taken = self.claimed()?;
        let mut superseded = Vec::new();
        for head in heads {
            if !resolutions.contains(head) || (head != finishing && taken.contains(head)) {
                continue;
            }
            let others: Vec<&str> = heads
                .iter()
                .filter(|h| *h != head)
                .map(String::as_str)
                .collect();
            let uncovered =
                self.log_ids(&format!("parents({head}) ~ ::({})", ids_revset(&others)))?;
            if uncovered.is_empty() {
                superseded.push(head.clone());
            }
        }
        Ok(superseded)
    }

    /// Adds a task to resolve the done node's conflicts. A conflicted parent
    /// is an unresolved resolution task, whose own resolution will be checked
    /// again when it's done. The task also feeds the unclaimed tasks the
    /// conflicting ones feed, so their workspaces start from the resolution
    /// instead of the conflict.
    fn add_resolution_task(&self) -> Result<Option<String>> {
        let conflicted =
            self.jj(&["log", "--no-graph", "-r", &self.done_node, "-T", "conflict"])?;
        if conflicted != "true" {
            return Ok(None);
        }
        let parents_revset = format!("parents({})", self.done_node);
        if !self
            .log_ids(&format!("{parents_revset} & conflicts()"))?
            .is_empty()
        {
            return Ok(None);
        }

        let parents = self.log_ids(&parents_revset)?;
        let parent_refs: Vec<&str> = parents.iter().map(String::as_str).collect();
        let titles = self.jj(&[
            "log",
            "--no-graph",
            "-r",
            &ids_revset(&parent_refs),
            "-T",
            r#"description.first_line() ++ "\n""#,
        ])?;
        let list = ["resolve", "--list", "-r", &self.done_node];
        let files = jj_allow_failure(Some(&self.main), self.snapshot, &list)?.stdout;
        let message = with_resolution_mark(&message(
            &format!(
                "Resolve conflicts between {}",
                titles.lines().collect::<Vec<_>>().join(", ")
            ),
            Some(&format!(
                "These finished tasks conflict when merged:\n\n{}",
                files.trim_end()
            )),
        ));
        let taken = self.claimed()?;
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        let fed = self.log_ids(&format!(
            "(children({parents_revset}) & ({})) ~ ({})",
            self.tasks_revset,
            ids_revset(&taken)
        ))?;
        let mut args = vec!["new", "--no-edit"];
        for parent in &parent_refs {
            args.extend(["-A", parent]);
        }
        // jj drops a -B target's parents that become ancestors of the new task.
        for child in fed
            .iter()
            .map(String::as_str)
            .chain([self.done_node.as_str()])
        {
            args.extend(["-B", child]);
        }
        args.extend(["-m", &message]);
        let new = self.jj_in(&self.main, &args)?;
        created_id(&new.stderr, &self.main, self.snapshot).map(Some)
    }

    /// The finished work merged cleanly, but conflicts with the integration
    /// node's other parents.
    fn warn_integration_conflicts(&self) -> Result<()> {
        let conflicted =
            self.jj(&["log", "--no-graph", "-r", &self.integrate, "-T", "conflict"])?;
        if conflicted == "true" {
            eprintln!(
                "{} has conflicts between the finished tasks and its other parents",
                self.integrate
            );
        }
        Ok(())
    }

    pub(crate) fn state(&self, id: &str) -> Result<State> {
        self.tasks()?
            .into_iter()
            .find(|t| t.id == id)
            .map(|t| t.state)
            .ok_or_else(|| Error::msg(format!("{id} isn't a task")))
    }

    /// Runs WORK holding the home directory's lock, so concurrent jeans
    /// commands change the graph one at a time.
    fn locked<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let lock = fs_err::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.home.join("lock"))?;
        lock.file().lock()?;
        work()
    }
}
