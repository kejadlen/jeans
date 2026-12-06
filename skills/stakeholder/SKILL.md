---
name: stakeholder
description: Use when asked to run a jeans team, act as the stakeholder for a goal, or track work for a team of agents in the jj commit graph. The main session owns the goal commit and hands tasks to jeans:developer subagents, up to the team size.
allowed-tools: Bash(command -v jeans) Bash(jeans guide *)
---

Run `jeans guide stakeholder` and follow the guide it prints. The guide comes
from the installed binary, so it describes the commands available in that
version.

If `command -v jeans` finds nothing, install jeans first. Download this
platform's archive from the latest release with
`gh release download --repo kejadlen/jeans --pattern 'jeans-<target>.tar.gz'`,
where `<target>` is `aarch64-apple-darwin`, `aarch64-unknown-linux-gnu`, or
`x86_64-unknown-linux-gnu`. Extract `jeans` from it and put it in a directory
on `PATH`, asking the user which one if none is obvious.

If the command fails, run `jeans` with no arguments for the command list.
