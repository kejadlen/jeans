# Run your first team

In this tutorial you run a small team of Claude Code agents on a demo
repository and watch them build a program. It takes a few minutes of your
attention and a few more of the agents' time.

You need [jj](https://jj-vcs.github.io/jj/) and
[Claude Code](https://claude.com/claude-code).

## Install the plugin

In Claude Code, run:

```text
/plugin marketplace add kejadlen/jeans
/plugin install jeans@jeans
```

## Make a demo repository

```bash
mkdir ~/src/local/jeans-demo && cd ~/src/local/jeans-demo
jj git init .
claude
```

## Give the session a goal

Ask the session to use `jeans:stakeholder` for a small goal with a team size
of 2. A good first goal is big enough to split and small enough to finish in
minutes, such as a Ruby CLI that converts temperatures, with tests.

The stakeholder agrees on acceptance criteria with you, creates the goal, and
adds the first tasks. Then it hands each ready task to a developer subagent.
Developers run in the background, so they stall on permission prompts unless
the session allows Bash commands and file edits in the repository and its
workspaces. The workspaces go in `~/.local/state/jeans/`, under a directory
that mirrors the repository's path.

## Watch it work

In a second terminal, in the demo repository, run:

```bash
jeans watch
```

The tree redraws each time a task is claimed, split, or finished. See
[Run jeans](how-to/install-jeans.md) if `jeans` isn't on your path.

## Review the result

When every task is done, the stakeholder checks the combined result against
your acceptance criteria and finishes the goal. The goal is then an ordinary
commit in your checkout. Run `jj log` to see it, and run the program the way
a user would.

To see the graph at each stage of a run like this one, read
[A run, step by step](walkthrough.md). To learn why it looks the way it
does, read [How jeans works](explanation.md).
