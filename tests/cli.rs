#![allow(clippy::unwrap_used)]

use std::process::Command;

#[test]
fn no_arguments_prints_the_command_list() {
    let out = Command::new(env!("CARGO_BIN_EXE_jeans")).output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), jeans::USAGE);
}

#[test]
fn guide_prints_the_embedded_guide() {
    for name in ["stakeholder", "developer"] {
        let out = Command::new(env!("CARGO_BIN_EXE_jeans"))
            .args(["guide", name])
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            jeans::guide(name).unwrap()
        );
    }
}

#[test]
fn guide_rejects_an_unknown_name() {
    let out = Command::new(env!("CARGO_BIN_EXE_jeans"))
        .args(["guide", "nobody"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}
