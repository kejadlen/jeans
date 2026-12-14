# jeans

jeans uses the jj commit graph as the task tracker for a team of Claude Code
agents. Every task is a commit, and its subtasks are its parents, so the
graph is the work breakdown and there's nothing to keep in sync with it.

```text
◇    goal [blocked]
├─╮
│ ◇  B [claimed]
◇ │  A [blocked]
◇ │  A.1 [ready]
├─╯
◆  trunk
```

One session acts as the stakeholder: it hands ready tasks to developer
subagents, and work moves from the leaves up to the goal.

## Install

In Claude Code:

```text
/plugin marketplace add kejadlen/jeans
/plugin install jeans@jeans
```

The `jeans` binary comes from a release that doesn't exist yet. See
[Run jeans](docs/how-to/install-jeans.md) for building it.

## Docs

- [Run your first team](docs/tutorial.md), a tutorial
- [A run, step by step](docs/walkthrough.md), with the graph at each stage
- How-to guides: [run jeans](docs/how-to/install-jeans.md),
  [watch a run](docs/how-to/watch-a-run.md),
  [change the team size](docs/how-to/change-team-size.md),
  [upgrade a goal](docs/how-to/upgrade-a-goal.md)
- [Reference](docs/reference.md): commands, states, config, layout
- [How jeans works](docs/explanation.md), including known rough edges
