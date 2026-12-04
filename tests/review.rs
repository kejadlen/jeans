// Properties from the adversarial review of the first property suite: each
// one failed against the code as it stood before the fixes that came with it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use std::process::Command;

use hegel::TestCase;
use hegel::generators::PrintableGenerator;
use hegel::generators::text;
use hegel::generators::{self as gs, Generator};
use jeans::created_commit;
use jeans::finished_message;
use jeans::short;

/// A line with no edge whitespace and no newline.
fn line() -> impl PrintableGenerator<String> {
    text()
        .alphabet("abcXYZ019 :-.")
        .min_size(1)
        .max_size(12)
        .filter(|s: &String| s.trim() == s)
}

fn paragraph() -> impl PrintableGenerator<String> {
    gs::vecs(line())
        .min_size(1)
        .max_size(3)
        .map(|lines| lines.join("\n"))
}

// --- finished_message ---

#[hegel::test]
fn finished_message_treats_crlf_like_lf(tc: TestCase) {
    let message = tc.draw(text().alphabet("ab: -\n"));
    let spec = tc.draw(text().alphabet("ab: -\n"));
    let crlf = |s: &str| s.replace('\n', "\r\n");

    let result = finished_message(&crlf(&message), &crlf(&spec));
    assert!(!result.contains('\r'), "{result:?}");
    assert_eq!(result, finished_message(&message, &spec));
}

#[hegel::test]
fn finished_message_reads_whitespace_only_lines_as_paragraph_breaks(tc: TestCase) {
    let paragraphs = tc.draw(gs::vecs(paragraph()).max_size(4));
    let spec = tc.draw(line());
    let blank = tc.draw(text().alphabet(" \t").max_size(3));

    assert_eq!(
        finished_message(&paragraphs.join(&format!("\n{blank}\n")), &spec),
        finished_message(&paragraphs.join("\n\n"), &spec),
    );
}

#[hegel::test]
fn finished_message_finds_trailers_behind_a_whitespace_only_line(tc: TestCase) {
    let body = format!("- {}", tc.draw(line()));
    let blank = tc.draw(text().alphabet(" \t").min_size(1).max_size(3));
    let trailer = "Assisted-by: Claude";
    let title = tc.draw(line());

    assert_eq!(
        finished_message(&format!("{body}\n{blank}\n{trailer}"), &title),
        format!("{body}\n\nTask: {title}\n\n{trailer}")
    );
}

#[hegel::test]
fn finished_message_keeps_the_spec_bodys_indentation(tc: TestCase) {
    let title = tc.draw(line());
    let first = tc.draw(line());
    let first_indent = " ".repeat(tc.draw(gs::integers::<usize>().max_value(4)));
    let rest =
        tc.draw(gs::vecs(gs::tuples!(gs::integers::<usize>().max_value(4), line())).max_size(3));
    let mut lines = vec![format!("{first_indent}{first}")];
    lines.extend(rest.iter().map(|(n, l)| format!("{}{l}", " ".repeat(*n))));

    let expected: Vec<String> = lines.iter().map(|l| format!("  {l}")).collect();
    assert_eq!(
        finished_message("", &format!("{title}\n{}", lines.join("\n"))),
        format!("Task: {title}\n\n{}", expected.join("\n"))
    );
}

#[hegel::test]
fn finished_message_has_no_trailing_space_for_an_empty_spec(tc: TestCase) {
    let spec = tc.draw(text().alphabet(" \t\n\r").max_size(5));
    let lead = tc.draw(gs::optional(line()));

    let result = finished_message(lead.as_deref().unwrap_or(""), &spec);
    let expected = match lead {
        Some(lead) => format!("{lead}\n\nTask:"),
        None => "Task:".to_owned(),
    };
    assert_eq!(result, expected, "spec {spec:?}");
}

// --- IDs ---

#[hegel::test]
fn short_takes_characters_not_bytes(tc: TestCase) {
    let id = tc.draw(text());
    let len = tc.draw(gs::integers::<usize>().max_value(10));
    assert_eq!(short(&id, len), id.chars().take(len).collect::<String>());
}

#[hegel::test]
fn created_commit_reads_an_ascii_id_whatever_follows(tc: TestCase) {
    let id = tc.draw(text().alphabet("abcxyz019_").min_size(1).max_size(12));
    let after = tc.draw(gs::sampled_from(vec!['é', 'ß', '٣', '中', 'Ω']));
    let stderr = format!("noise\nCreated new commit {id}{after} more\n");
    assert_eq!(created_commit(&stderr), Some(id.as_str()));
}

// --- flag handling ---

#[hegel::test(test_cases = 40)]
fn global_flags_may_precede_the_command(tc: TestCase) {
    let mut groups = vec![vec!["guide"], vec!["stakeholder"]];
    let color = tc.draw(gs::sampled_from(vec![
        vec![],
        vec!["--color", "never"],
        vec!["--color=always"],
    ]));
    let goal = tc.draw(gs::sampled_from(vec![
        vec![],
        vec!["--goal", "g"],
        vec!["--goal=g"],
    ]));
    for flag in [color, goal] {
        let at = tc.draw(gs::integers::<usize>().max_value(groups.len()));
        groups.insert(at, flag);
    }
    let args = groups.concat();

    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_jeans"))
            .args(args)
            .output()
            .unwrap()
    };
    let got = run(&args);
    let want = run(&["guide", "stakeholder"]);
    assert!(got.status.success(), "{args:?}: {:?}", got.stderr);
    assert_eq!(got.stdout, want.stdout, "{args:?}");
}
