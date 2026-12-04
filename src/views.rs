use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;
use std::time::Instant;

use crate::Error;
use crate::Result;
use crate::color::Paint;
use crate::graph::Jeans;
use crate::graph::STATES;
use crate::graph::State;
use crate::graph::Task;
use crate::graph::ids_revset;
use crate::message::short;

/// What `jeans watch` redraws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum WatchView {
    #[default]
    Tree,
    Board,
}

const LOG_TEMPLATE: &str = r#"change_id.short(12) ++ " " ++ description.first_line() ++ "\n""#;

impl Jeans {
    pub(crate) fn ready(&self) -> Result<Vec<String>> {
        Ok(self
            .tasks()?
            .into_iter()
            .filter(|t| t.state == State::Ready)
            .map(|t| t.id)
            .collect())
    }

    /// `jj log` of the tasks in VIEW, each ID followed by its state.
    pub(crate) fn log(&self, view: Option<&str>, task: Option<&str>) -> Result<String> {
        let tasks = self.tasks()?;
        let ids_in = |keep: &dyn Fn(State) -> bool| {
            let ids: Vec<&str> = tasks
                .iter()
                .filter(|t| keep(t.state))
                .map(|t| t.id.as_str())
                .collect();
            ids_revset(&ids)
        };
        let revset = match view {
            None => format!("{} | trunk()", self.tasks_revset),
            Some("open") => ids_in(&|s| s != State::Done),
            Some("under") => format!(
                "::{} & ({})",
                self.resolve_view_task("under", task)?,
                self.tasks_revset
            ),
            Some("path") => format!(
                "{}::{}",
                self.resolve_view_task("path", task)?,
                self.goal_revset
            ),
            Some(view) => match STATES.into_iter().find(|s| s.name() == view) {
                Some(state) => ids_in(&|s| s == state),
                None => format!("({view}) & ({})", self.tasks_revset),
            },
        };
        let out = self.jj(&["log", "-r", &revset, "-T", LOG_TEMPLATE])?;
        Ok(self.label_ids(&out, &tasks))
    }

    /// An outline with the goal at the root, followed by any resolution
    /// tasks under the done node that feed no other task. Each task sits under
    /// the tasks it feeds. A task feeding more than one other task is printed
    /// once and referenced after. Everything feeding a done task is done too,
    /// so its subtree collapses to a count.
    pub(crate) fn tree(&self, root: Option<&str>, depth: Option<usize>) -> Result<String> {
        let tasks = self.tasks()?;
        let roots = match root {
            Some(root) => vec![self.resolve(root)?],
            None => {
                let mut roots = self.log_ids(&self.goal_revset)?;
                roots.extend(self.log_ids(&format!(
                    "heads(({}) ~ ::{})",
                    self.tasks_revset, self.goal_revset
                ))?);
                roots
            }
        };
        let mut tree = Tree {
            jeans: self,
            by_id: tasks.iter().map(|t| (t.id.as_str(), t)).collect(),
            depth,
            lines: Vec::new(),
            seen: HashSet::new(),
        };
        for id in &roots {
            tree.visit(id, "", "", 0)?;
        }
        Ok(tree.lines.join("\n"))
    }

    /// One section per state, for ROOT and what feeds it.
    pub(crate) fn board(&self, root: Option<&str>) -> Result<String> {
        let tasks = self.tasks()?;
        let by_id: HashMap<&str, &Task> = tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        let scope = match root {
            Some(root) => {
                let under = format!("::{} & ({})", self.resolve(root)?, self.tasks_revset);
                self.log_ids(&under)?
            }
            None => tasks.iter().map(|t| t.id.clone()).collect(),
        };
        let mut sections = Vec::new();
        for state in STATES {
            let mut section = Vec::new();
            for task in scope.iter().filter_map(|id| by_id.get(id.as_str())) {
                if task.state == state {
                    section.push(format!(
                        "  {} {}",
                        self.paint(short(&task.id, 8), Paint::Id),
                        task.title
                    ));
                }
            }
            let heading = format!("{} ({})", state.name().to_uppercase(), section.len());
            section.insert(0, self.paint(&heading, state.paint()));
            sections.push(section.join("\n"));
        }
        Ok(sections.join("\n\n"))
    }

    /// Redraws VIEW whenever jj records an operation, until `stop` is set.
    pub(crate) fn watch(
        &self,
        view: WatchView,
        task: Option<&str>,
        depth: Option<usize>,
        stop: &Arc<AtomicBool>,
        out: &mut impl std::io::Write,
    ) -> Result<()> {
        let interval = Duration::from_secs(1);
        let mut last = None;
        while !stop.load(Ordering::Relaxed) {
            // A terminal's ^C also kills the jj child mid-call, which is no error.
            if let Err(e) = self.redraw(view, task, depth, &mut last, out)
                && !stop.load(Ordering::Relaxed)
            {
                return Err(e);
            }
            let deadline = Instant::now()
                .checked_add(interval)
                .unwrap_or_else(Instant::now);
            while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        Ok(())
    }

    /// Draws VIEW unless jj's latest operation is still LAST.
    fn redraw(
        &self,
        view: WatchView,
        task: Option<&str>,
        depth: Option<usize>,
        last: &mut Option<String>,
        out: &mut impl std::io::Write,
    ) -> Result<()> {
        let op = self.jj(&["op", "log", "-n1", "--no-graph", "-T", "id"])?;
        if last.as_ref() != Some(&op) {
            let frame = match view {
                WatchView::Board => self.board(task)?,
                WatchView::Tree => self.tree(task, depth)?,
            };
            writeln!(out, "\x1b[H\x1b[2J{frame}")?;
            out.flush()?;
            *last = Some(op);
        }
        Ok(())
    }

    /// A task's state, workspace, and description.
    pub(crate) fn show(&self, rev: &str) -> Result<String> {
        let id = self.resolve(rev)?;
        let state = self.state(&id)?;
        let description = self.jj(&["log", "--no-graph", "-r", &id, "-T", "description"])?;
        Ok(format!(
            "{}\n{}\n{description}",
            self.paint(state.name(), state.paint()),
            self.workspace_path(&id)
        ))
    }

    fn resolve_view_task(&self, view: &'static str, task: Option<&str>) -> Result<String> {
        self.resolve(task.ok_or(Error::MissingViewTask { view })?)
    }

    /// Follows each task ID in jj's log output with the task's state.
    fn label_ids(&self, out: &str, tasks: &[Task]) -> String {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut labeled = String::with_capacity(out.len());
        let mut rest = out;
        while let Some(start) = rest.find(is_word) {
            let (before, from_word) = rest.split_at(start);
            let end = from_word.find(|c| !is_word(c)).unwrap_or(from_word.len());
            let (word, after) = from_word.split_at(end);
            labeled.push_str(before);
            if word.len() == 12 && word.bytes().all(|b| (b'k'..=b'z').contains(&b)) {
                labeled.push_str(&self.paint(word, Paint::Id));
                if let Some(task) = tasks.iter().find(|t| t.id.starts_with(word)) {
                    labeled.push(' ');
                    labeled.push_str(&self.state_label(task.state));
                }
            } else {
                labeled.push_str(word);
            }
            rest = after;
        }
        labeled.push_str(rest);
        labeled
    }
}

struct Tree<'a> {
    jeans: &'a Jeans,
    by_id: HashMap<&'a str, &'a Task>,
    depth: Option<usize>,
    lines: Vec<String>,
    seen: HashSet<String>,
}

impl<'a> Tree<'a> {
    fn visit(&mut self, id: &str, lead: &str, branch: &str, level: usize) -> Result<()> {
        let task = self.task(id)?;
        let label = format!(
            "{lead}{branch}{} {} {}",
            self.jeans.paint(short(id, 8), Paint::Id),
            task.title,
            self.jeans.state_label(task.state)
        );
        let children = self.subtasks(task);
        if self.seen.contains(id) {
            self.lines.push(format!("{label} (see above)"));
        } else if !children.is_empty() && (task.state == State::Done || Some(level) == self.depth) {
            let mut below = HashSet::new();
            self.count(task, &mut below);
            let kind = if task.state == State::Done {
                "done"
            } else {
                "more"
            };
            self.lines
                .push(format!("{label} (+{} {kind})", below.len()));
        } else {
            self.lines.push(label);
            self.seen.insert(id.to_owned());
            let child_lead = match branch {
                "├── " => format!("{lead}│   "),
                "└── " => format!("{lead}    "),
                _ => lead.to_owned(),
            };
            let last = children.len().saturating_sub(1);
            for (i, child) in children.iter().enumerate() {
                let branch = if i == last {
                    "└── "
                } else {
                    "├── "
                };
                self.visit(child, &child_lead, branch, level.saturating_add(1))?;
            }
        }
        Ok(())
    }

    fn task(&self, id: &str) -> Result<&'a Task> {
        self.by_id.get(id).copied().ok_or_else(|| Error::NotATask {
            task: id.to_owned(),
        })
    }

    fn subtasks(&self, task: &Task) -> Vec<String> {
        task.parents
            .iter()
            .filter(|p| self.by_id.contains_key(p.as_str()))
            .cloned()
            .collect()
    }

    fn count(&self, task: &Task, below: &mut HashSet<String>) {
        for child in self.subtasks(task) {
            if let Some(child_task) = self.by_id.get(child.as_str()).copied() {
                self.count(child_task, below);
            }
            below.insert(child);
        }
    }
}
