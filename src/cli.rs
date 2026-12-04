use std::ffi::OsString;
use std::io::IsTerminal as _;
use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use clap::Parser;
use clap::Subcommand;

use crate::ColorWhen;
use crate::Result;
use crate::Role;
use crate::WatchView;
use crate::color_enabled;
use crate::graph::Jeans;
use crate::guide;
use crate::init::Init;
use crate::init::init;

/// Parses ARGS (starting with the program name), runs the command, and
/// returns the exit status. Usage errors and `--help` exit through clap.
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let cli = Cli::parse_from(args);
    let stdout = std::io::stdout();
    match cli.run(&mut stdout.lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("jeans: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Track a team of agents' work as tasks in the jj commit graph.
#[derive(Debug, PartialEq, Eq, Parser)]
#[command(name = "jeans", arg_required_else_help = true)]
pub struct Cli {
    /// The goal to work on.
    ///
    /// Without it, a command uses the goal its TASK feeds, then the goal the
    /// current workspace's task feeds, then the repo's only goal.
    #[arg(long, global = true, value_name = "NAME", allow_hyphen_values = true)]
    pub goal: Option<String>,

    /// When to color output [default: auto].
    #[arg(long, global = true, value_enum, value_name = "WHEN")]
    pub color: Option<ColorWhen>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Make the goal commit. Needs --goal.
    Init {
        title: String,
        /// The goal's description, such as its acceptance criteria.
        #[arg(
            short = 'm',
            long = "message",
            value_name = "BODY",
            allow_hyphen_values = true
        )]
        body: Option<String>,
        /// How many developers may run at once.
        #[arg(
            long,
            value_name = "N",
            default_value_t = 3,
            value_parser = clap::value_parser!(i64).range(1..),
            allow_hyphen_values = true
        )]
        team: i64,
        /// Where task workspaces go [default: <repo>.jeans beside the repo].
        #[arg(long, value_name = "DIR", allow_hyphen_values = true)]
        home: Option<String>,
    },
    /// Insert a task before the goal or another task, and print its ID.
    ///
    /// Without --after, the task is based on the finished work, or on trunk
    /// when nothing is finished.
    Add {
        title: String,
        /// The task's description: what done looks like.
        #[arg(
            short = 'm',
            long = "message",
            value_name = "BODY",
            allow_hyphen_values = true
        )]
        body: Option<String>,
        /// The task the new one feeds [default: the goal].
        #[arg(long, value_name = "TASK", allow_hyphen_values = true)]
        before: Option<String>,
        /// A task the new one waits on. Repeat for more than one.
        #[arg(long, value_name = "TASK", allow_hyphen_values = true)]
        after: Vec<String>,
    },
    /// List ready task IDs.
    Ready,
    /// The jj log of the tasks, each with its state.
    Log {
        /// ready, claimed, blocked, done, open (not done), under TASK (TASK
        /// and what feeds it), path TASK (TASK up to the goal), or a revset.
        view: Option<String>,
        /// The TASK for `under` and `path`.
        task: Option<String>,
    },
    /// The same as log with no VIEW.
    Status,
    /// An outline from TASK down, collapsing done subtrees.
    Tree {
        /// Where the outline starts [default: the goal].
        task: Option<String>,
        #[command(flatten)]
        depth: Depth,
    },
    /// One section per state, for TASK and what feeds it.
    Board {
        /// [default: the goal]
        task: Option<String>,
    },
    /// Redraw the tree or board whenever the graph changes.
    Watch {
        #[arg(value_enum, default_value_t)]
        view: WatchView,
        /// [default: the goal]
        task: Option<String>,
        #[command(flatten)]
        depth: Depth,
    },
    /// Print a task's state, workspace, and description.
    Show { task: String },
    /// Replace a task's description.
    Describe {
        task: String,
        #[arg(short = 'm', long, allow_hyphen_values = true)]
        message: String,
    },
    /// Make TASK's workspace, and print its path.
    Claim { task: String },
    /// Finish a task.
    ///
    /// Squashes the workspace in, puts MESSAGE above the task's description,
    /// marks the task done, and removes the workspace.
    Done {
        task: String,
        #[arg(short = 'm', long, allow_hyphen_values = true)]
        message: Option<String>,
    },
    /// Squash the workspace in and remove it, leaving the task not done.
    Release { task: String },
    /// Print how many developers may run at once.
    TeamSize,
    /// Print the stakeholder's or developer's guide.
    Guide { role: Role },
}

#[derive(Debug, PartialEq, Eq, clap::Args)]
pub struct Depth {
    /// Collapse anything more than N levels down.
    #[arg(long = "depth", value_name = "N", allow_hyphen_values = true)]
    pub levels: Option<usize>,
}

impl Cli {
    fn run(self, out: &mut impl Write) -> Result<()> {
        let color = color_enabled(
            self.color.unwrap_or_default(),
            std::io::stdout().is_terminal(),
            std::env::var_os("NO_COLOR").as_deref(),
        );
        let goal = self.goal.as_deref();
        let jeans = |hint: Option<&str>| Jeans::new(color, true, goal, hint);

        match &self.command {
            Command::Init {
                title,
                body,
                team,
                home,
            } => {
                let id = init(&Init {
                    title,
                    goal,
                    body: body.as_deref(),
                    team_size: *team,
                    home: home.as_deref(),
                })?;
                puts(out, &id)
            }
            Command::Add {
                title,
                body,
                before,
                after,
            } => {
                let before = before.as_deref();
                let id = jeans(before)?.add(title, body.as_deref(), before, after)?;
                puts(out, &id)
            }
            Command::Ready => puts_lines(out, &jeans(None)?.ready()?),
            Command::Log { view, task } => {
                let task = task.as_deref();
                puts(out, &jeans(task)?.log(view.as_deref(), task)?)
            }
            Command::Status => puts(out, &jeans(None)?.log(None, None)?),
            Command::Tree { task, depth } => {
                let task = task.as_deref();
                puts(out, &jeans(task)?.tree(task, depth.levels)?)
            }
            Command::Board { task } => {
                let task = task.as_deref();
                puts(out, &jeans(task)?.board(task)?)
            }
            Command::Watch { view, task, depth } => {
                let stop = Arc::new(AtomicBool::new(false));
                signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
                let task = task.as_deref();
                let jeans = Jeans::new(color, false, goal, task)?;
                jeans.watch(*view, task, depth.levels, &stop, out)
            }
            Command::Show { task } => puts(out, &jeans(Some(task))?.show(task)?),
            Command::Describe { task, message } => jeans(Some(task))?.describe(task, message),
            Command::Claim { task } => puts(out, &jeans(Some(task))?.claim(task)?),
            Command::Done { task, message } => {
                puts(out, &jeans(Some(task))?.done(task, message.as_deref())?)
            }
            Command::Release { task } => puts(out, &jeans(Some(task))?.release(task)?),
            Command::TeamSize => puts(out, &jeans(None)?.team_size()?.to_string()),
            Command::Guide { role } => Ok(write!(out, "{}", guide(*role))?),
        }
    }
}

/// Prints TEXT and a newline, unless TEXT already ends with one.
fn puts(out: &mut impl Write, text: &str) -> Result<()> {
    if text.ends_with('\n') {
        write!(out, "{text}")?;
    } else {
        writeln!(out, "{text}")?;
    }
    Ok(())
}

/// Prints each line, or a blank line for none.
fn puts_lines(out: &mut impl Write, lines: &[String]) -> Result<()> {
    if lines.is_empty() {
        writeln!(out)?;
    }
    for line in lines {
        puts(out, line)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn the_cli_is_well_formed() {
        Cli::command().debug_assert();
    }

    #[test]
    fn puts_adds_a_missing_newline() {
        let mut out = Vec::new();
        puts(&mut out, "a").unwrap();
        puts(&mut out, "b\n").unwrap();
        puts_lines(&mut out, &[]).unwrap();
        puts_lines(&mut out, &["c".to_owned()]).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "a\nb\n\nc\n");
    }
}
