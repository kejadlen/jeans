use std::ffi::OsString;
use std::io::IsTerminal as _;
use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::Error;
use crate::Result;
use crate::USAGE;
use crate::color_enabled;
use crate::graph::Jeans;
use crate::init::Init;
use crate::init::init;

/// Runs the jeans command in ARGS (without the program name), printing its
/// output, and returns the exit status.
pub fn run(args: Vec<OsString>) -> ExitCode {
    let stdout = std::io::stdout();
    match dispatch(args, &mut stdout.lock()) {
        Ok(Exit::Success) => ExitCode::SUCCESS,
        Ok(Exit::Usage) => {
            eprint!("{USAGE}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("jeans: {e}");
            ExitCode::FAILURE
        }
    }
}

enum Exit {
    Success,
    Usage,
}

/// The flags every command accepts, wherever they sit among its arguments.
#[derive(Default)]
pub struct Opts {
    pub body: Option<String>,
    pub team: Option<i64>,
    pub home: Option<String>,
    pub before: Option<String>,
    pub after: Vec<String>,
    pub depth: Option<i64>,
    pub color: Option<String>,
    pub goal: Option<String>,
}

fn dispatch(args: Vec<OsString>, out: &mut impl Write) -> Result<Exit> {
    let args = args
        .into_iter()
        .map(|arg| {
            arg.into_string()
                .map_err(|arg| Error::msg(format!("{} isn't UTF-8", arg.display())))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter();
    let (opts, mut args) = parse(args)?;
    let command = if args.is_empty() {
        String::new()
    } else {
        args.remove(0)
    };
    let color = color_enabled(
        opts.color.as_deref().unwrap_or("auto"),
        std::io::stdout().is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    );
    let goal = opts.goal.as_deref();
    let jeans = |hint: Option<&str>| Jeans::new(color, true, goal, hint);
    let arg = |i: usize| args.get(i).map(String::as_str);
    let required = |what: &str| arg(0).ok_or_else(|| Error::msg(format!("{command} needs {what}")));
    let depth = opts.depth.and_then(|d| usize::try_from(d).ok());

    match command.as_str() {
        "init" => {
            let id = init(&Init {
                title: required("TITLE")?,
                goal,
                body: opts.body.as_deref(),
                team_size: opts.team.unwrap_or(3),
                home: opts.home.as_deref(),
            })?;
            puts(out, &id)?;
        }
        "add" => {
            let before = opts.before.as_deref();
            let id = jeans(before)?.add(
                required("TITLE")?,
                opts.body.as_deref(),
                before,
                &opts.after,
            )?;
            puts(out, &id)?;
        }
        "ready" => puts_lines(out, &jeans(None)?.ready()?)?,
        "log" => puts(out, &jeans(arg(1))?.log(arg(0), arg(1))?)?,
        "status" => puts(out, &jeans(None)?.log(None, None)?)?,
        "tree" => puts(out, &jeans(arg(0))?.tree(arg(0), depth)?)?,
        "board" => puts(out, &jeans(arg(0))?.board(arg(0))?)?,
        "watch" => {
            let stop = Arc::new(AtomicBool::new(false));
            signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
            let jeans = Jeans::new(color, false, goal, arg(1))?;
            jeans.watch(arg(0).unwrap_or("tree"), arg(1), depth, &stop, out)?;
        }
        "show" => {
            let task = required("TASK")?;
            puts(out, &jeans(Some(task))?.show(task)?)?;
        }
        "describe" => {
            let task = required("TASK")?;
            let message = opts
                .body
                .as_deref()
                .ok_or_else(|| Error::msg("describe needs -m MESSAGE"))?;
            jeans(Some(task))?.describe(task, message)?;
        }
        "claim" => {
            let task = required("TASK")?;
            puts(out, &jeans(Some(task))?.claim(task)?)?;
        }
        "done" => {
            let task = required("TASK")?;
            puts(out, &jeans(Some(task))?.done(task, opts.body.as_deref())?)?;
        }
        "release" => {
            let task = required("TASK")?;
            puts(out, &jeans(Some(task))?.release(task)?)?;
        }
        "team-size" => puts(out, &jeans(None)?.team_size()?.to_string())?,
        "guide" => {
            let text = arg(0)
                .and_then(crate::guide)
                .ok_or_else(|| Error::msg("guide needs stakeholder or developer"))?;
            write!(out, "{text}")?;
        }
        _ => return Ok(Exit::Usage),
    }
    Ok(Exit::Success)
}

/// Splits ARGS into flags and positional arguments the way Ruby's
/// OptionParser does: flags anywhere, values attached or as the next
/// argument, and everything after `--` positional.
pub fn parse(mut args: impl Iterator<Item = String>) -> Result<(Opts, Vec<String>)> {
    let mut opts = Opts::default();
    let mut positional = Vec::new();
    while let Some(arg) = args.next() {
        let (flag, attached) = if arg == "--" {
            positional.extend(args.by_ref());
            break;
        } else if let Some(long) = arg.strip_prefix("--") {
            match long.split_once('=') {
                Some((name, value)) => (format!("--{name}"), Some(value.to_owned())),
                None => (arg.clone(), None),
            }
        } else if let Some(value) = arg.strip_prefix("-m") {
            (
                "-m".to_owned(),
                Some(value).filter(|v| !v.is_empty()).map(str::to_owned),
            )
        } else if arg.starts_with('-') && arg != "-" {
            return Err(Error::msg(format!("invalid option: {arg}")));
        } else {
            positional.push(arg);
            continue;
        };

        let known = [
            "-m", "--team", "--home", "--before", "--after", "--depth", "--color", "--goal",
        ];
        if !known.contains(&flag.as_str()) {
            return Err(Error::msg(format!("invalid option: {flag}")));
        }
        let value = attached
            .or_else(|| args.next())
            .ok_or_else(|| Error::msg(format!("missing argument: {flag}")))?;
        let invalid = || Error::msg(format!("invalid argument: {flag} {value}"));
        match flag.as_str() {
            "-m" => opts.body = Some(value),
            "--team" => opts.team = Some(parse_at_least(&value, 1, &flag)?),
            "--home" => opts.home = Some(value),
            "--before" => opts.before = Some(value),
            "--after" => opts.after.push(value),
            "--depth" => opts.depth = Some(parse_at_least(&value, 0, &flag)?),
            "--color" if ["always", "never", "auto"].contains(&value.as_str()) => {
                opts.color = Some(value);
            }
            "--color" => return Err(invalid()),
            _ => opts.goal = Some(value),
        }
    }
    Ok((opts, positional))
}

fn parse_at_least(value: &str, min: i64, flag: &str) -> Result<i64> {
    let invalid = |why: &str| Error::msg(format!("invalid argument: {flag} {value}{why}"));
    let n: i64 = value.parse().map_err(|_| invalid(""))?;
    if n < min {
        return Err(invalid(&format!(" (must be at least {min})")));
    }
    Ok(n)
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

/// Prints each line, or a blank line for none, like Ruby's `puts []`.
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
    use super::*;

    fn parsed(args: &[&str]) -> Result<(Opts, Vec<String>)> {
        parse(args.iter().map(|a| (*a).to_owned()))
    }

    fn error(args: &[&str]) -> String {
        parsed(args).err().unwrap().to_string()
    }

    #[test]
    fn flags_go_anywhere() {
        let (opts, args) = parsed(&[
            "a",
            "--depth",
            "2",
            "-m",
            "- one",
            "--after=x",
            "--after",
            "y",
            "b",
            "--",
            "--c",
        ])
        .unwrap();
        assert_eq!(args, ["a", "b", "--c"]);
        assert_eq!(opts.depth, Some(2));
        assert_eq!(opts.body.as_deref(), Some("- one"));
        assert_eq!(opts.after, ["x", "y"]);
    }

    #[test]
    fn every_flag_sets_its_option() {
        let (opts, args) = parsed(&[
            "-mbody", "--team", "4", "--home", "h", "--before", "t", "--color", "never", "--goal",
            "g", "-",
        ])
        .unwrap();
        assert_eq!(args, ["-"]);
        assert_eq!(opts.body.as_deref(), Some("body"));
        assert_eq!(opts.team, Some(4));
        assert_eq!(opts.home.as_deref(), Some("h"));
        assert_eq!(opts.before.as_deref(), Some("t"));
        assert_eq!(opts.color.as_deref(), Some("never"));
        assert_eq!(opts.goal.as_deref(), Some("g"));
    }

    #[test]
    fn bad_flags_are_errors() {
        assert_eq!(error(&["-x"]), "invalid option: -x");
        assert_eq!(error(&["--nope"]), "invalid option: --nope");
        assert_eq!(error(&["--team"]), "missing argument: --team");
        assert_eq!(error(&["--team", "x"]), "invalid argument: --team x");
        assert_eq!(error(&["--depth=x"]), "invalid argument: --depth x");
        assert_eq!(
            error(&["--color", "sometimes"]),
            "invalid argument: --color sometimes"
        );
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
