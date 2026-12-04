#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects
    )
)]

/// The command list `jeans` prints when run with no arguments.
pub const USAGE: &str = "\
usage: jeans <command> [args] [--goal NAME] [--color WHEN]

  init TITLE --goal NAME [-m BODY] [--team N] [--home DIR]
  add TITLE [-m BODY] [--before TASK] [--after TASK]...
  ready
  log [VIEW]
  status
  tree [TASK] [--depth N]
  board [TASK]
  watch [tree|board] [TASK] [--depth N]
  show TASK
  describe TASK -m MESSAGE
  claim TASK
  done TASK -m MESSAGE
  release TASK
  team-size
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_lists_every_command() {
        for command in [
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
        ] {
            assert!(USAGE.contains(&format!("  {command}")), "missing {command}");
        }
    }
}
