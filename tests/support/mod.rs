//! A temp repo with a goal, and helpers that run jeans and jj in it.

#![allow(dead_code)]

use std::ffi::OsStr;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;

pub const JEANS: &str = env!("CARGO_BIN_EXE_jeans");
pub const DONE: &str = r#"bookmarks(exact:"jeans/thing/done")"#;

pub struct Sandbox {
    // Held for its Drop, which removes the directory.
    _tmp: tempfile::TempDir,
    pub tmp: PathBuf,
    pub repo: PathBuf,
    pub config: PathBuf,
    pub goal: String,
}

impl Sandbox {
    /// A repo at `repo` whose goal "thing" has a team size of 2.
    pub fn new() -> Self {
        let mut sandbox = Self::bare("repo");
        let home = sandbox.tmp.join("jeans");
        sandbox.goal = sandbox.jeans([
            OsStr::new("init"),
            OsStr::new("ship the thing"),
            OsStr::new("--goal"),
            OsStr::new("thing"),
            OsStr::new("--team"),
            OsStr::new("2"),
            OsStr::new("--home"),
            home.as_os_str(),
        ]);
        sandbox
    }

    /// An empty jj repo at NAME, with no goal yet.
    pub fn bare(name: &str) -> Self {
        let tmp_dir = tempfile::tempdir().unwrap();
        // Canonical, so paths jeans prints compare equal on macOS's /private/var.
        let tmp = tmp_dir.path().canonicalize().unwrap();
        // Keeps the developer's own jj config, like a trunk() alias, out of the tests.
        let config = tmp.join("jj-config.toml");
        fs_err::write(
            &config,
            "user.name = \"Test\"\nuser.email = \"test@example.com\"\n",
        )
        .unwrap();
        let sandbox = Self {
            _tmp: tmp_dir,
            repo: tmp.join(name),
            tmp,
            config,
            goal: String::new(),
        };
        sandbox.use_repo(name);
        sandbox
    }

    /// Makes and switches to a fresh jj repo at NAME.
    pub fn use_repo(&self, name: &str) -> PathBuf {
        let repo = self.tmp.join(name);
        fs_err::create_dir_all(&repo).unwrap();
        self.sh_in(&repo, ["git", "init", "."]);
        repo
    }

    pub fn command(&self, program: &str, dir: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(dir)
            .env("JJ_CONFIG", &self.config)
            .env("XDG_STATE_HOME", self.tmp.join("state"))
            .env_remove("NO_COLOR");
        command
    }

    pub fn run_in<I, S>(&self, dir: &Path, args: I) -> Output
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.command(JEANS, dir).args(args).output().unwrap()
    }

    /// Runs jeans in the repo, asserts it succeeded, and returns its stdout
    /// stripped.
    pub fn jeans<I, S>(&self, args: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.jeans_in(&self.repo, args)
    }

    pub fn jeans_in<I, S>(&self, dir: &Path, args: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<_> = args.into_iter().map(|a| a.as_ref().to_owned()).collect();
        let out = self.run_in(dir, &args);
        assert!(
            out.status.success(),
            "jeans {args:?} failed: {}",
            String::from_utf8(out.stderr).unwrap()
        );
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    /// Runs jeans in the repo, asserts it failed with exit status 1, and
    /// returns its stderr stripped.
    pub fn jeans_fails<I, S>(&self, args: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.jeans_exits(1, args)
    }

    /// Runs jeans in the repo, asserts clap rejected the arguments with exit
    /// status 2, and returns its stderr stripped.
    pub fn usage_error<I, S>(&self, args: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.jeans_exits(2, args)
    }

    fn jeans_exits<I, S>(&self, code: i32, args: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let out = self.run_in(&self.repo, args);
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        String::from_utf8(out.stderr).unwrap().trim().to_owned()
    }

    /// Runs jj in the repo and returns its stdout.
    pub fn sh<I, S>(&self, args: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.sh_in(&self.repo, args)
    }

    pub fn sh_in<I, S>(&self, dir: &Path, args: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let out = self.command("jj", dir).args(args).output().unwrap();
        assert!(
            out.status.success(),
            "jj failed: {}",
            String::from_utf8(out.stderr).unwrap()
        );
        String::from_utf8(out.stdout).unwrap()
    }

    pub fn claim(&self, task: &str) -> PathBuf {
        PathBuf::from(self.jeans(["claim", task]))
    }

    /// Reusing the task's title as the commit title keeps the views' labels
    /// stable.
    pub fn finish(&self, task: &str) {
        let title = self.title(task);
        self.jeans(["done", task, "-m", &title]);
    }

    pub fn title(&self, rev: &str) -> String {
        self.sh([
            "log",
            "--no-graph",
            "-r",
            rev,
            "-T",
            "description.first_line()",
        ])
    }

    pub fn description(&self, rev: &str) -> String {
        self.sh(["log", "--no-graph", "-r", rev, "-T", "description"])
    }

    pub fn change_id(&self, rev: &str) -> String {
        self.sh(["log", "--no-graph", "-r", rev, "-T", "change_id"])
    }

    pub fn parents(&self, rev: &str) -> Vec<String> {
        lines(&self.sh([
            "log",
            "--no-graph",
            "-r",
            &format!("parents({rev})"),
            "-T",
            r#"change_id ++ "\n""#,
        ]))
    }

    pub fn ready(&self) -> Vec<String> {
        lines(&self.jeans(["ready"]))
    }
}

pub fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

pub fn sorted(mut items: Vec<String>) -> Vec<String> {
    items.sort();
    items
}

pub fn short(id: &str, len: usize) -> &str {
    &id[..len]
}

/// The 12-character change IDs in TEXT, in order.
pub fn ids_in(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() == 12 && w.bytes().all(|b| (b'k'..=b'z').contains(&b)))
        .map(str::to_owned)
        .collect()
}
