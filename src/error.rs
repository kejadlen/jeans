use camino::Utf8PathBuf;

use crate::State;

/// Everything that stops a jeans command. The binary renders it with miette.
#[derive(Debug, thiserror::Error, miette::Diagnostic)]
pub enum Error {
    #[error("jj {command} failed:\n{stderr}")]
    Jj { command: String, stderr: String },

    #[error("{key} isn't set")]
    #[diagnostic(help("run `jeans init` in the repository first"))]
    NotInitialized { key: String },

    #[error("jeans-goal is a goal from an older jeans")]
    #[diagnostic(help("see \"Upgrading a goal from before named goals\" in the README"))]
    LegacyGoal,

    #[error("jeans.team-size is {value}, not a number")]
    #[diagnostic(help("set it with `jj config set --repo jeans.team-size N`"))]
    TeamSize { value: String },

    #[error("init needs --goal NAME")]
    #[diagnostic(help("{GOAL_NAME}"))]
    MissingGoalName,

    #[error("{name} isn't a goal name")]
    #[diagnostic(help("{GOAL_NAME}"))]
    InvalidGoalName { name: String },

    #[error("can't find the XDG state directory without HOME")]
    #[diagnostic(help("set HOME, or pick where workspaces go with --home DIR"))]
    NoStateHome,

    #[error("this repo already has a goal named {goal}")]
    #[diagnostic(help("pick another name with --goal NAME"))]
    GoalExists { goal: String },

    #[error("there's no goal named {goal}")]
    #[diagnostic(help("the goals are {goals}"))]
    UnknownGoal { goal: String, goals: Names },

    #[error("this repo has goals {goals}")]
    #[diagnostic(help("pick one with --goal NAME"))]
    AmbiguousGoal { goals: Names },

    #[error("{task} feeds goals {goals}")]
    #[diagnostic(help("pick one with --goal NAME"))]
    TaskFeedsGoals { task: String, goals: Names },

    #[error("there's no goal to add to")]
    #[diagnostic(help("make one with `jeans init TITLE --goal NAME`"))]
    NoGoal,

    #[error("{rev} resolves to {count} commits")]
    #[diagnostic(help("name a single task, such as by its change ID"))]
    NotOneCommit { rev: String, count: usize },

    #[error("{task} isn't a task")]
    NotATask { task: String },

    #[error("log {view} needs TASK")]
    #[diagnostic(help("name the task, as in `jeans log {view} TASK`"))]
    MissingViewTask { view: &'static str },

    #[error("{task} is done")]
    #[diagnostic(help("add follow-up work before a task that isn't done"))]
    AddBeforeDone { task: String },

    #[error("{task} is {state}, not ready")]
    NotReady { task: String, state: State },

    #[error("{task} is claimed, not ready")]
    #[diagnostic(help("if its developer has stopped, `jeans release {task}` frees it"))]
    AlreadyClaimed { task: String },

    #[error("{task} is claimed")]
    #[diagnostic(help(
        "only the developer in {workspace} can change it; `jeans release {task}` frees it"
    ))]
    ClaimedElsewhere {
        task: String,
        workspace: Utf8PathBuf,
    },

    #[error("{task} is outside your task {current}")]
    #[diagnostic(help("report it to the stakeholder instead"))]
    OutsideScope { task: String, current: String },

    #[error("{task} has claimed tasks above it: {claimed}")]
    #[diagnostic(help(
        "describing it would strand their workspaces; wait for them to finish, or free them with `jeans release TASK`"
    ))]
    ClaimedAbove { task: String, claimed: Names },

    #[error("{task} isn't claimed")]
    NotClaimed { task: String },

    #[error("done needs -m MESSAGE")]
    #[diagnostic(help("pass -m with a commit message for the finished work"))]
    MissingMessage,

    #[error("{task} has conflicts")]
    #[diagnostic(help("resolve them in its workspace, then run `jeans done` again"))]
    TaskConflicted { task: String },

    #[error("the working copy in {workspace} has conflicts")]
    #[diagnostic(help("resolve them there, then run the command again"))]
    WorkspaceConflicted { workspace: Utf8PathBuf },

    #[error("couldn't find the new commit in jj's output:\n{stderr}")]
    NoCreatedCommit { stderr: String },

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error("jj printed output that isn't UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    #[error("{} isn't a UTF-8 path", .0.as_path().display())]
    Path(#[from] camino::FromPathBufError),
}

pub type Result<T> = std::result::Result<T, Error>;

const GOAL_NAME: &str = "a goal name is letters, digits, '.', '_', and '-', starting with a letter or digit, such as --goal parser";

/// Goal or task names, listed with commas, or "none" for an empty list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names(pub Vec<String>);

impl std::fmt::Display for Names {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_empty() {
            f.write_str("none")
        } else {
            f.write_str(&self.0.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use miette::Diagnostic as _;

    use super::*;

    #[test]
    fn names_list_with_commas_or_say_none() {
        assert_eq!(Names(vec![]).to_string(), "none");
        assert_eq!(Names(vec!["a".into(), "b".into()]).to_string(), "a, b");
    }

    #[test]
    fn help_interpolates_fields() {
        let error = Error::UnknownGoal {
            goal: "x".into(),
            goals: Names(vec!["a".into()]),
        };
        assert_eq!(error.help().unwrap().to_string(), "the goals are a");
    }

    #[test]
    fn a_missing_new_commit_shows_what_jj_printed() {
        let error = Error::NoCreatedCommit {
            stderr: "Nothing changed.".into(),
        };
        assert!(error.to_string().ends_with("Nothing changed."));
    }
}
