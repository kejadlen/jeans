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

use hegel::TestCase;
use hegel::generators::PrintableGenerator;
use hegel::generators::text;
use hegel::generators::{self as gs, Generator};
use jeans::Opts;
use jeans::color_enabled;
use jeans::finished_message;
use jeans::parse_args;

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

/// What `parse_args` should produce, built up as arguments are generated.
#[derive(Default)]
struct Model {
    body: Option<String>,
    team: Option<i64>,
    home: Option<String>,
    before: Option<String>,
    after: Vec<String>,
    depth: Option<i64>,
    color: Option<String>,
    goal: Option<String>,
    positional: Vec<String>,
}

fn parse(args: &[String]) -> jeans::Result<(Opts, Vec<String>)> {
    parse_args(args.iter().cloned())
}

/// A flag and its value, spelled `--flag value` or `--flag=value`.
fn spell(tc: &TestCase, flag: &str, value: &str) -> Vec<String> {
    if tc.draw(gs::booleans()) {
        vec![format!("{flag}={value}")]
    } else {
        vec![flag.to_owned(), value.to_owned()]
    }
}

/// A positional argument: anything that doesn't look like a flag.
fn positional() -> impl PrintableGenerator<String> {
    text().filter(|s: &String| !s.starts_with('-') || s == "-")
}

#[hegel::test]
fn parse_reads_flags_in_any_order_and_spelling(tc: TestCase) {
    let mut args = Vec::new();
    let mut model = Model::default();
    let items = tc.draw(gs::integers::<usize>().max_value(10));
    for _ in 0..items {
        match tc.draw(gs::integers::<u8>().max_value(8)) {
            0 => {
                let p = tc.draw(positional());
                args.push(p.clone());
                model.positional.push(p);
            }
            1 => {
                let v = tc.draw(text());
                if !v.is_empty() && tc.draw(gs::booleans()) {
                    args.push(format!("-m{v}"));
                } else {
                    args.extend(["-m".to_owned(), v.clone()]);
                }
                model.body = Some(v);
            }
            2 => {
                let v = tc.draw(gs::integers::<i64>().min_value(1));
                args.extend(spell(&tc, "--team", &v.to_string()));
                model.team = Some(v);
            }
            3 => {
                let v = tc.draw(gs::integers::<i64>().min_value(0));
                args.extend(spell(&tc, "--depth", &v.to_string()));
                model.depth = Some(v);
            }
            4 => {
                let v = tc.draw(text());
                args.extend(spell(&tc, "--home", &v));
                model.home = Some(v);
            }
            5 => {
                let v = tc.draw(text());
                args.extend(spell(&tc, "--before", &v));
                model.before = Some(v);
            }
            6 => {
                let v = tc.draw(text());
                args.extend(spell(&tc, "--after", &v));
                model.after.push(v);
            }
            7 => {
                let v = tc.draw(gs::sampled_from(vec!["always", "never", "auto"]));
                args.extend(spell(&tc, "--color", v));
                model.color = Some(v.to_owned());
            }
            _ => {
                let v = tc.draw(text());
                args.extend(spell(&tc, "--goal", &v));
                model.goal = Some(v);
            }
        }
    }
    if tc.draw(gs::booleans()) {
        let tail = tc.draw(gs::vecs(text()).max_size(4));
        args.push("--".to_owned());
        args.extend(tail.iter().cloned());
        model.positional.extend(tail);
    }

    let (opts, positional) = parse(&args).unwrap_or_else(|e| panic!("{args:?} failed: {e}"));
    assert_eq!(opts.body, model.body, "{args:?}");
    assert_eq!(opts.team, model.team, "{args:?}");
    assert_eq!(opts.home, model.home, "{args:?}");
    assert_eq!(opts.before, model.before, "{args:?}");
    assert_eq!(opts.after, model.after, "{args:?}");
    assert_eq!(opts.depth, model.depth, "{args:?}");
    assert_eq!(opts.color, model.color, "{args:?}");
    assert_eq!(opts.goal, model.goal, "{args:?}");
    assert_eq!(positional, model.positional, "{args:?}");
}

const FLAGS: [&str; 8] = [
    "-m", "--team", "--home", "--before", "--after", "--depth", "--color", "--goal",
];

fn error_of(args: &[String]) -> String {
    match parse(args) {
        Ok(_) => panic!("{args:?} parsed"),
        Err(e) => e.to_string(),
    }
}

#[hegel::test]
fn parse_rejects_unknown_long_flags(tc: TestCase) {
    let name = tc.draw(
        text()
            .min_size(1)
            .filter(|n: &String| !n.contains('=') && !FLAGS.contains(&format!("--{n}").as_str())),
    );
    let mut args = tc.draw(gs::vecs(positional()).max_size(3));
    let flag = format!("--{name}");
    if tc.draw(gs::booleans()) {
        args.push(format!("{flag}={}", tc.draw(text())));
    } else {
        args.push(flag.clone());
    }
    assert_eq!(error_of(&args), format!("invalid option: {flag}"));
}

#[hegel::test]
fn parse_rejects_unknown_short_flags(tc: TestCase) {
    let rest = tc.draw(
        text()
            .min_size(1)
            .filter(|s: &String| !s.starts_with(['-', 'm'])),
    );
    let arg = format!("-{rest}");
    assert_eq!(
        error_of(std::slice::from_ref(&arg)),
        format!("invalid option: {arg}")
    );
}

#[hegel::test]
fn parse_rejects_a_flag_missing_its_value(tc: TestCase) {
    let flag = tc.draw(gs::sampled_from(FLAGS.to_vec()));
    let mut args = tc.draw(gs::vecs(positional()).max_size(3));
    args.push(flag.to_owned());
    assert_eq!(error_of(&args), format!("missing argument: {flag}"));
}

#[hegel::test]
fn parse_rejects_numeric_flags_without_a_number(tc: TestCase) {
    let flag = tc.draw(gs::sampled_from(vec!["--team", "--depth"]));
    let value = tc.draw(text().filter(|s: &String| s.parse::<i64>().is_err()));
    let args = spell(&tc, flag, &value);
    assert_eq!(error_of(&args), format!("invalid argument: {flag} {value}"));
}

#[hegel::test]
fn parse_accepts_only_known_color_values(tc: TestCase) {
    let value = tc.draw(gs::one_of(vec![
        gs::sampled_from(vec!["always", "never", "auto"])
            .map(str::to_owned)
            .boxed_printable(),
        text().boxed_printable(),
    ]));
    let known = ["always", "never", "auto"].contains(&value.as_str());
    let args = spell(&tc, "--color", &value);
    match parse(&args) {
        Ok((opts, _)) => {
            assert!(known, "{value:?} was accepted");
            assert_eq!(opts.color, Some(value));
        }
        Err(e) => {
            assert!(!known, "{value:?} was rejected: {e}");
            assert_eq!(e.to_string(), format!("invalid argument: --color {value}"));
        }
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
    let when = if always { "always" } else { "never" };
    assert_eq!(color_enabled(when, tty, env.as_deref()), always);
}

#[hegel::test]
fn auto_never_colors_a_non_terminal(tc: TestCase) {
    let env = tc.draw(env_var());
    let env = no_color(&env);
    assert!(!color_enabled("auto", false, env.as_deref()));
}

#[hegel::test]
fn auto_honors_a_non_empty_no_color(tc: TestCase) {
    let tty = tc.draw(gs::booleans());
    let value = tc.draw(text().min_size(1));
    assert!(!color_enabled("auto", tty, Some(OsStr::new(&value))));
}

#[hegel::test]
fn auto_colors_a_terminal_when_no_color_is_unset_or_empty(tc: TestCase) {
    let env = tc.draw(gs::optional(gs::just(String::new())));
    let env = no_color(&env);
    assert!(color_enabled("auto", true, env.as_deref()));
}

#[hegel::test]
fn any_other_color_value_behaves_like_auto(tc: TestCase) {
    let when = tc.draw(text().filter(|s: &String| s != "always" && s != "never"));
    let tty = tc.draw(gs::booleans());
    let env = tc.draw(env_var());
    let env = no_color(&env);
    assert_eq!(
        color_enabled(&when, tty, env.as_deref()),
        color_enabled("auto", tty, env.as_deref())
    );
}
