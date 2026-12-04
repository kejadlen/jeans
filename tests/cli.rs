#![allow(clippy::unwrap_used)]

use std::process::Command;

#[test]
fn no_arguments_prints_the_command_list() {
    let out = Command::new(env!("CARGO_BIN_EXE_jeans")).output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), jeans::USAGE);
}
