#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod support;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use jeans::Role;
use support::Sandbox;

const COMMANDS: [&str; 15] = [
    "init",
    "add",
    "ready",
    "log",
    "status",
    "tree",
    "board",
    "watch",
    "show",
    "describe",
    "claim",
    "done",
    "release",
    "team-size",
    "guide",
];

fn lists_every_command(help: &str) {
    for command in COMMANDS {
        assert!(
            help.contains(&format!("\n  {command} ")),
            "missing {command}"
        );
    }
}

#[test]
fn help_lists_every_command() {
    let s = Sandbox::new();
    let out = s.run_in(&s.repo, ["--help"]);
    assert!(out.status.success());
    lists_every_command(&String::from_utf8(out.stdout).unwrap());
}

#[test]
fn every_command_has_help() {
    let s = Sandbox::new();
    for command in COMMANDS {
        let out = s.run_in(&s.repo, [command, "--help"]);
        assert!(out.status.success(), "{command}");
        let help = String::from_utf8(out.stdout).unwrap();
        assert!(
            help.contains(&format!("Usage: jeans {command}")),
            "{command}: {help}"
        );
    }
}

#[test]
fn no_command_prints_help_and_fails() {
    let s = Sandbox::new();
    let out = s.run_in(&s.repo, [] as [&str; 0]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stdout, b"");
    lists_every_command(&String::from_utf8(out.stderr).unwrap());
}

#[test]
fn an_unknown_command_is_a_usage_error() {
    let s = Sandbox::new();
    let out = s.run_in(&s.repo, ["nope"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("unrecognized subcommand 'nope'")
    );
}

#[test]
fn commands_name_their_missing_arguments() {
    let s = Sandbox::new();
    assert!(s.usage_error(["show"]).contains("<TASK>"));
    assert!(s.usage_error(["init", "--goal", "x"]).contains("<TITLE>"));
    assert!(
        s.usage_error(["describe", &s.goal])
            .contains("--message <MESSAGE>")
    );
    assert!(
        s.usage_error(["tree", "--depth"])
            .contains("a value is required for '--depth <N>'")
    );
}

#[test]
fn arguments_must_be_utf8() {
    let s = Sandbox::new();
    let out = s.run_in(&s.repo, [OsStr::new("show"), OsStr::from_bytes(b"\xff")]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("invalid UTF-8")
    );
}

#[test]
fn guide_prints_the_embedded_guide() {
    let s = Sandbox::new();
    for (name, role) in [
        ("stakeholder", Role::Stakeholder),
        ("developer", Role::Developer),
    ] {
        let out = s.run_in(&s.repo, ["guide", name]);
        assert!(out.status.success());
        assert_eq!(String::from_utf8(out.stdout).unwrap(), jeans::guide(role));
    }
}

#[test]
fn guide_rejects_an_unknown_name() {
    let s = Sandbox::new();
    assert!(s.usage_error(["guide"]).contains("<ROLE>"));
    assert!(
        s.usage_error(["guide", "nobody"])
            .contains("[possible values: stakeholder, developer]")
    );
}
