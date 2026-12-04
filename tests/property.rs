// Property tests exercise invariants that hold across all inputs; unit tests
// in the modules pin down known-good fixtures.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use std::ffi::OsStr;

use clap::Parser as _;
use clap::error::ErrorKind;
use hegel::TestCase;
use hegel::generators::PrintableGenerator;
use hegel::generators::text;
use hegel::generators::{self as gs, Generator};
use jeans::Cli;
use jeans::ColorWhen;
use jeans::Command;
use jeans::color_enabled;
use jeans::finished_message;

/// A line with no edge whitespace and no newline, so trimming and paragraph
/// splitting leave it alone.
fn line() -> impl PrintableGenerator<String> {
    text()
        .alphabet("abcXYZ019 :-.")
        .min_size(1)
        .max_size(12)
        .filter(|s: &String| s.trim() == s)
}

fn newlines(tc: &TestCase, min: usize) -> String {
    "\n".repeat(tc.draw(gs::integers::<usize>().min_value(min).max_value(min + 2)))
}

/// A paragraph whose first line starts with `- `, so it can never be read as
/// trailers.
fn body_paragraph(tc: &TestCase) -> String {
    let first = tc.draw(line());
    let rest = tc.draw(gs::vecs(line()).max_size(2));
    let mut lines = vec![format!("- {first}")];
    lines.extend(rest);
    lines.join("\n")
}

/// A `Key: value` paragraph, each entry optionally wrapped onto indented
/// continuation lines.
fn trailer_paragraph(tc: &TestCase) -> String {
    let entries = tc.draw(
        gs::vecs(gs::tuples!(
            text().alphabet("abcAZ09-").min_size(1).max_size(6),
            line(),
            gs::vecs(line()).max_size(2),
            gs::sampled_from(vec!["  ", " ", "\t"]),
        ))
        .min_size(1)
        .max_size(3),
    );
    let mut lines = Vec::new();
    for (key, value, wraps, indent) in entries {
        lines.push(format!("{key}: {value}"));
        lines.extend(wraps.into_iter().map(|w| format!("{indent}{w}")));
    }
    lines.join("\n")
}

fn padding(tc: &TestCase) -> String {
    tc.draw(text().alphabet(" \t\n").max_size(4))
}

// --- finished_message ---

#[hegel::test]
fn finished_message_puts_the_spec_between_the_message_and_its_trailers(tc: TestCase) {
    let n_body = tc.draw(gs::integers::<usize>().max_value(3));
    let body: Vec<String> = (0..n_body).map(|_| body_paragraph(&tc)).collect();
    let trailers = tc.draw(gs::booleans()).then(|| trailer_paragraph(&tc));

    let mut paragraphs = body.clone();
    paragraphs.extend(trailers.clone());
    let mut message = padding(&tc);
    for (i, paragraph) in paragraphs.iter().enumerate() {
        if i > 0 {
            message.push_str(&newlines(&tc, 2));
        }
        message.push_str(paragraph);
    }
    message.push_str(&padding(&tc));

    let title = tc.draw(line());
    let spec_body = tc.draw(gs::booleans()).then(|| {
        let first = tc.draw(line());
        let middle = tc.draw(
            gs::vecs(gs::one_of(vec![
                line().boxed_printable(),
                gs::sampled_from(vec![String::new(), "  ".to_owned()]).boxed_printable(),
            ]))
            .max_size(4),
        );
        let last = tc.draw(line());
        let mut lines = vec![first];
        lines.extend(middle);
        lines.push(last);
        lines
    });
    let mut spec = format!("{}{title}", padding(&tc));
    if let Some(lines) = &spec_body {
        spec.push('\n');
        spec.push_str(&lines.join("\n"));
    }
    spec.push_str(&padding(&tc));

    // A message that is only a trailer-shaped paragraph has no body to trail,
    // so that paragraph stays in front of the spec.
    let (lead, trailing) = match (body.is_empty(), trailers) {
        (true, Some(only)) => (vec![only], None),
        (_, trailers) => (body, trailers),
    };
    let mut expected = lead;
    expected.push(format!("Task: {title}"));
    if let Some(lines) = spec_body {
        let indented: Vec<String> = lines
            .iter()
            .map(|l| {
                if l.trim().is_empty() {
                    String::new()
                } else {
                    format!("  {l}")
                }
            })
            .collect();
        expected.push(indented.join("\n"));
    }
    expected.extend(trailing);

    assert_eq!(
        finished_message(&message, &spec),
        expected.join("\n\n"),
        "message {message:?}, spec {spec:?}"
    );
}

fn non_whitespace_chars(s: &str) -> Vec<char> {
    let mut chars: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    chars.sort_unstable();
    chars
}

#[hegel::test]
fn finished_message_loses_and_invents_nothing_but_the_task_label(tc: TestCase) {
    let message = tc.draw(text());
    let spec = tc.draw(text());
    let result = finished_message(&message, &spec);
    assert_eq!(
        non_whitespace_chars(&result),
        non_whitespace_chars(&format!("{message}Task:{spec}")),
        "message {message:?}, spec {spec:?}, result {result:?}"
    );
}

#[hegel::test]
fn finished_message_leaves_a_last_paragraph_that_is_not_all_trailers_in_place(tc: TestCase) {
    let body = body_paragraph(&tc);
    let trailer = trailer_paragraph(&tc);
    // One unindented line that isn't `Key: value` spoils an otherwise valid block.
    let spoiler = tc.draw(line().filter(|l: &String| !l.contains(": ")));
    let near = format!("{trailer}\n{spoiler}");
    let title = tc.draw(line());

    assert_eq!(
        finished_message(&format!("{body}\n\n{near}"), &title),
        format!("{body}\n\n{near}\n\nTask: {title}")
    );
}

// --- argument parsing ---

fn parse(args: &[String]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("jeans".to_owned()).chain(args.iter().cloned()))
}

fn error_kind(args: &[String]) -> ErrorKind {
    match parse(args) {
        Ok(cli) => panic!("{args:?} parsed as {cli:?}"),
        Err(e) => e.kind(),
    }
}

/// A flag and its value, spelled `--flag value` or `--flag=value`.
fn spell(tc: &TestCase, flag: &str, value: &str) -> Vec<String> {
    if tc.draw(gs::booleans()) {
        vec![format!("{flag}={value}")]
    } else {
        vec![flag.to_owned(), value.to_owned()]
    }
}

/// `-m`'s value in any of its spellings. clap reads `-m=v` as `v`, so the
/// attached short spelling is only drawn when it can't be confused with that.
fn spell_message(tc: &TestCase, value: &str) -> Vec<String> {
    match tc.draw(gs::integers::<u8>().max_value(2)) {
        0 if !value.is_empty() && !value.starts_with('=') => vec![format!("-m{value}")],
        1 => vec!["-m".to_owned(), value.to_owned()],
        _ => spell(tc, "--message", value),
    }
}

/// A flag value, often one that looks like a flag, `--`, or a command name.
fn value() -> impl PrintableGenerator<String> {
    gs::one_of(vec![
        text().boxed_printable(),
        text().map(|s: String| format!("-{s}")).boxed_printable(),
        gs::sampled_from(vec![
            "", "-", "--", "- one", "-m", "--goal", "=x", "ready", "help",
        ])
        .map(str::to_owned)
        .boxed_printable(),
    ])
}

/// A positional argument: anything that doesn't look like a flag.
fn positional() -> impl PrintableGenerator<String> {
    text().filter(|s: &String| !s.starts_with('-') || s == "-")
}

/// Inserts ITEM at a drawn position among ITEMS.
fn insert_anywhere(tc: &TestCase, items: &mut Vec<Vec<String>>, item: Vec<String>) {
    let at = tc.draw(gs::integers::<usize>().max_value(items.len()));
    items.insert(at, item);
}

/// Draws `--goal` and `--color`, each maybe absent, and returns their
/// spellings with the values they set.
fn global_flags(tc: &TestCase) -> (Vec<Vec<String>>, Option<String>, Option<ColorWhen>) {
    let mut flags = Vec::new();
    let goal = tc.draw(gs::optional(value()));
    if let Some(goal) = &goal {
        flags.push(spell(tc, "--goal", goal));
    }
    let color = tc.draw(gs::optional(gs::sampled_from(vec![
        ("always", ColorWhen::Always),
        ("never", ColorWhen::Never),
        ("auto", ColorWhen::Auto),
    ])));
    if let Some((name, _)) = color {
        flags.push(spell(tc, "--color", name));
    }
    (flags, goal, color.map(|(_, c)| c))
}

#[hegel::test]
fn add_reads_its_flags_in_any_order_and_spelling(tc: TestCase) {
    let title = tc.draw(value());
    let body = tc.draw(gs::optional(value()));
    let before = tc.draw(gs::optional(value()));
    let after = tc.draw(gs::vecs(value()).max_size(3));
    let (globals, goal, color) = global_flags(&tc);

    let mut flags = Vec::new();
    if let Some(body) = &body {
        insert_anywhere(&tc, &mut flags, spell_message(&tc, body));
    }
    if let Some(before) = &before {
        insert_anywhere(&tc, &mut flags, spell(&tc, "--before", before));
    }
    // --after keeps its values in order, so only its position among the
    // other flags is drawn.
    let mut at = 0;
    for value in &after {
        at = tc.draw(gs::integers::<usize>().min_value(at).max_value(flags.len()));
        flags.insert(at, spell(&tc, "--after", value));
        at += 1;
    }
    // A global flag may also come before the command.
    let mut leading = Vec::new();
    for flag in globals {
        if tc.draw(gs::booleans()) {
            leading.push(flag);
        } else {
            insert_anywhere(&tc, &mut flags, flag);
        }
    }
    // A title that looks like a flag has to come after `--`.
    let title_args = if title.starts_with('-') || tc.draw(gs::booleans()) {
        flags.push(vec!["--".to_owned(), title.clone()]);
        None
    } else {
        Some(vec![title.clone()])
    };
    if let Some(title_args) = title_args {
        insert_anywhere(&tc, &mut flags, title_args);
    }

    let mut args = leading.concat();
    args.push("add".to_owned());
    args.extend(flags.concat());

    let cli = parse(&args).unwrap_or_else(|e| panic!("{args:?} failed: {e}"));
    assert_eq!(
        cli,
        Cli {
            goal,
            color,
            command: Command::Add {
                title,
                body,
                before,
                after,
            },
        },
        "{args:?}"
    );
}

/// A command with a fixed number of positionals, and a valid set of them.
fn command_with_positionals(tc: &TestCase) -> Vec<String> {
    let (command, n) = tc.draw(gs::sampled_from(vec![
        ("ready", 0),
        ("status", 0),
        ("team-size", 0),
        ("tree", 1),
        ("board", 1),
        ("log", 2),
        ("show", 1),
        ("claim", 1),
        ("release", 1),
        ("add", 1),
    ]));
    let mut args = vec![command.to_owned()];
    for _ in 0..n {
        args.push(tc.draw(positional()));
    }
    args
}

#[hegel::test]
fn a_command_rejects_one_positional_too_many(tc: TestCase) {
    let mut args = command_with_positionals(&tc);
    assert!(parse(&args).is_ok(), "{args:?}");
    args.push(tc.draw(positional()));
    assert_eq!(error_kind(&args), ErrorKind::UnknownArgument, "{args:?}");
}

/// The long flags each command in `command_with_positionals` knows.
const KNOWN_LONG: [&str; 8] = [
    "goal", "color", "help", "message", "before", "after", "depth", "team",
];

#[hegel::test]
fn unknown_long_flags_are_rejected(tc: TestCase) {
    let name = tc.draw(
        text()
            .min_size(1)
            .filter(|n: &String| !n.contains('=') && !KNOWN_LONG.contains(&n.as_str())),
    );
    let mut args = command_with_positionals(&tc);
    let flag = format!("--{name}");
    let at = tc.draw(gs::integers::<usize>().min_value(1).max_value(args.len()));
    if tc.draw(gs::booleans()) {
        args.insert(at, format!("{flag}={}", tc.draw(text())));
    } else {
        args.insert(at, flag);
    }
    assert_eq!(error_kind(&args), ErrorKind::UnknownArgument, "{args:?}");
}

#[hegel::test]
fn unknown_short_flags_are_rejected(tc: TestCase) {
    // -h asks for help, and -m is the only other short flag.
    let rest = tc.draw(
        text()
            .min_size(1)
            .filter(|s: &String| !s.starts_with(['-', 'h', 'm'])),
    );
    let mut args = command_with_positionals(&tc);
    args.push(format!("-{rest}"));
    assert_eq!(error_kind(&args), ErrorKind::UnknownArgument, "{args:?}");
}

#[hegel::test]
fn a_flag_missing_its_value_is_rejected(tc: TestCase) {
    let (command, flag) = tc.draw(gs::sampled_from(vec![
        ("show", "--goal"),
        ("show", "--color"),
        ("add", "-m"),
        ("add", "--message"),
        ("add", "--before"),
        ("add", "--after"),
        ("tree", "--depth"),
        ("watch", "--depth"),
        ("init", "--team"),
        ("init", "--home"),
    ]));
    let args = vec![command.to_owned(), "X".to_owned(), flag.to_owned()];
    assert_eq!(error_kind(&args), ErrorKind::InvalidValue, "{args:?}");
}

#[hegel::test]
fn a_single_valued_flag_may_not_repeat(tc: TestCase) {
    let (command, flag) = tc.draw(gs::sampled_from(vec![
        ("add", "-m"),
        ("add", "--before"),
        ("tree", "--depth"),
        ("init", "--team"),
        ("init", "--home"),
        ("show", "--goal"),
        ("show", "--color"),
    ]));
    let value = |tc: &TestCase| match flag {
        "--depth" | "--team" => "1".to_owned(),
        "--color" => "never".to_owned(),
        _ => tc.draw(value()),
    };
    let mut args = vec![command.to_owned(), "X".to_owned()];
    args.extend(spell(&tc, flag, &value(&tc)));
    args.extend(spell(&tc, flag, &value(&tc)));
    assert_eq!(error_kind(&args), ErrorKind::ArgumentConflict, "{args:?}");
}

// clap keeps a global flag's occurrences before and after the command apart,
// so giving it on both sides isn't a repeat: the one after the command wins.
#[hegel::test]
fn a_global_flag_after_the_command_overrides_one_before_it(tc: TestCase) {
    let first = tc.draw(value());
    let second = tc.draw(value());
    let mut args = spell(&tc, "--goal", &first);
    args.push("ready".to_owned());
    args.extend(spell(&tc, "--goal", &second));
    let cli = parse(&args).unwrap_or_else(|e| panic!("{args:?} failed: {e}"));
    assert_eq!(cli.goal, Some(second), "{args:?}");
}

#[hegel::test]
fn a_flag_belongs_to_its_own_commands(tc: TestCase) {
    let (command, flag) = tc.draw(gs::sampled_from(vec![
        ("team-size", "--team"),
        ("show", "--depth"),
        ("board", "--depth"),
        ("tree", "-m"),
        ("done", "--before"),
        ("add", "--home"),
        ("init", "--after"),
    ]));
    let mut args = vec![command.to_owned(), "X".to_owned()];
    args.truncate(if command == "team-size" { 1 } else { 2 });
    args.extend(spell(&tc, flag, "1"));
    assert_eq!(error_kind(&args), ErrorKind::UnknownArgument, "{args:?}");
}

#[hegel::test]
fn team_is_accepted_only_when_at_least_one(tc: TestCase) {
    let value = tc.draw(gs::one_of(vec![
        gs::integers::<i64>()
            .map(|n| n.to_string())
            .boxed_printable(),
        text().boxed_printable(),
    ]));
    let mut args = vec!["init".to_owned(), "T".to_owned()];
    args.extend(spell(&tc, "--team", &value));
    match value.parse::<i64>() {
        Ok(n) if n >= 1 => match parse(&args) {
            Ok(Cli {
                command: Command::Init { team, .. },
                ..
            }) => assert_eq!(team, n),
            other => panic!("{args:?} gave {other:?}"),
        },
        _ => assert_eq!(error_kind(&args), ErrorKind::ValueValidation, "{args:?}"),
    }
}

#[hegel::test]
fn depth_is_accepted_only_when_not_negative(tc: TestCase) {
    let value = tc.draw(gs::one_of(vec![
        gs::integers::<i64>()
            .map(|n| n.to_string())
            .boxed_printable(),
        text().boxed_printable(),
    ]));
    let mut args = vec!["tree".to_owned()];
    args.extend(spell(&tc, "--depth", &value));
    match value.parse::<usize>() {
        Ok(n) => match parse(&args) {
            Ok(Cli {
                command: Command::Tree { depth, .. },
                ..
            }) => assert_eq!(depth.levels, Some(n)),
            other => panic!("{args:?} gave {other:?}"),
        },
        Err(_) => assert_eq!(error_kind(&args), ErrorKind::ValueValidation, "{args:?}"),
    }
}

#[hegel::test]
fn color_accepts_only_known_values(tc: TestCase) {
    let value = tc.draw(gs::one_of(vec![
        gs::sampled_from(vec!["always", "never", "auto"])
            .map(str::to_owned)
            .boxed_printable(),
        text().boxed_printable(),
    ]));
    let mut args = spell(&tc, "--color", &value);
    args.push("ready".to_owned());
    let expected = match value.as_str() {
        "always" => Some(ColorWhen::Always),
        "never" => Some(ColorWhen::Never),
        "auto" => Some(ColorWhen::Auto),
        _ => None,
    };
    match (parse(&args), expected) {
        (Ok(cli), Some(color)) => assert_eq!(cli.color, Some(color)),
        (Err(e), None) => assert_eq!(e.kind(), ErrorKind::InvalidValue, "{args:?}"),
        (got, _) => panic!("{args:?} gave {got:?}"),
    }
}

// --- color resolution ---

fn no_color(value: &Option<String>) -> Option<std::ffi::OsString> {
    value.as_deref().map(std::ffi::OsString::from)
}

fn env_var() -> impl PrintableGenerator<Option<String>> {
    gs::optional(gs::one_of(vec![
        gs::just(String::new()).boxed_printable(),
        text().boxed_printable(),
    ]))
}

#[hegel::test]
fn always_and_never_ignore_the_terminal_and_no_color(tc: TestCase) {
    let always = tc.draw(gs::booleans());
    let tty = tc.draw(gs::booleans());
    let env = tc.draw(env_var());
    let env = no_color(&env);
    let when = if always {
        ColorWhen::Always
    } else {
        ColorWhen::Never
    };
    assert_eq!(color_enabled(when, tty, env.as_deref()), always);
}

#[hegel::test]
fn auto_never_colors_a_non_terminal(tc: TestCase) {
    let env = tc.draw(env_var());
    let env = no_color(&env);
    assert!(!color_enabled(ColorWhen::Auto, false, env.as_deref()));
}

#[hegel::test]
fn auto_honors_a_non_empty_no_color(tc: TestCase) {
    let tty = tc.draw(gs::booleans());
    let value = tc.draw(text().min_size(1));
    assert!(!color_enabled(
        ColorWhen::Auto,
        tty,
        Some(OsStr::new(&value))
    ));
}

#[hegel::test]
fn auto_colors_a_terminal_when_no_color_is_unset_or_empty(tc: TestCase) {
    let env = tc.draw(gs::optional(gs::just(String::new())));
    let env = no_color(&env);
    assert!(color_enabled(ColorWhen::Auto, true, env.as_deref()));
}
