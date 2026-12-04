#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod support;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use support::Sandbox;

#[test]
fn an_unknown_command_prints_the_command_list() {
    let s = Sandbox::new();
    for args in [&[][..], &["nope"][..]] {
        let out = s.run_in(&s.repo, args);
        assert!(!out.status.success());
        assert_eq!(out.stdout, b"");
        assert_eq!(String::from_utf8(out.stderr).unwrap(), jeans::USAGE);
    }
}

#[test]
fn commands_name_their_missing_arguments() {
    let s = Sandbox::new();
    assert_eq!(s.jeans_fails(["show"]), "jeans: show needs TASK");
    assert_eq!(
        s.jeans_fails(["init", "--goal", "x"]),
        "jeans: init needs TITLE"
    );
    assert_eq!(
        s.jeans_fails(["describe", &s.goal]),
        "jeans: describe needs -m MESSAGE"
    );
    assert_eq!(
        s.jeans_fails(["tree", "--depth"]),
        "jeans: missing argument: --depth"
    );
}

#[test]
fn arguments_must_be_utf8() {
    let s = Sandbox::new();
    let out = s.run_in(&s.repo, [OsStr::new("show"), OsStr::from_bytes(b"\xff")]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("isn't UTF-8")
    );
}

#[test]
fn guide_prints_the_embedded_guide() {
    let s = Sandbox::new();
    for name in ["stakeholder", "developer"] {
        let out = s.run_in(&s.repo, ["guide", name]);
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            jeans::guide(name).unwrap()
        );
    }
}

#[test]
fn guide_rejects_an_unknown_name() {
    let s = Sandbox::new();
    for args in [&["guide"][..], &["guide", "nobody"][..]] {
        assert_eq!(
            s.jeans_fails(args),
            "jeans: guide needs stakeholder or developer"
        );
    }
}
