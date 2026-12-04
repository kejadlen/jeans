# Reference

## Commands

`jeans` with no arguments lists every command. Agents call these to change the
graph:

| Command | Effect |
|---|---|
| `init TITLE --goal NAME [-m BODY] [--team N] [--home DIR]` | Creates the goal |
| `add TITLE [-m BODY] [--before TASK] [--after TASK]...` | Inserts a task. Without `--after`, the task is based on the finished work, or on trunk when nothing is finished |
| `claim TASK` | Creates the task's workspace and prints its path |
| `done TASK -m MESSAGE` | Finishes the task |
| `release TASK` | Gives the task back unfinished |
| `describe TASK -m MESSAGE` | Replaces the task's description |

`done` puts MESSAGE above the task's spec, which stays under a `Task:` line,
with the message's trailers moved to the end. Finishing the goal abandons the
done node, so the goal takes its place under the integration node, and deletes
both bookmarks. That leaves an ordinary commit to review or open a PR for.

Each of these holds a file lock, because jj has no repository lock. Run from a
developer's workspace, `add` and `describe` reach only that developer's task
and its subtasks. From outside, they refuse to change a claimed task.

The remaining commands are `ready` (ready task IDs), `show TASK` (a task's
state, workspace, and description), `team-size`, and `guide stakeholder` or
`guide developer`, which print the agents' guides.

### Choosing the goal

Every command takes `--goal NAME`. Without it, a command uses the goal that
its TASK feeds, then the goal that the current workspace's task feeds, then
the repository's only goal. A task that feeds two goals needs `--goal`.

### Views

Views are read-only, and each can narrow to part of a large graph.

| Command | Prints |
|---|---|
| `log [VIEW]` | `jj log` with each task's state. A VIEW is `ready`, `claimed`, `blocked`, `done`, `open`, `under TASK`, `path TASK`, or any revset |
| `status` | The same as `log` with no VIEW |
| `tree [TASK] [--depth N]` | An outline from the goal, or from TASK, down to the leaves. Done subtrees collapse to a count |
| `board [TASK]` | One section per state, stacked vertically |
| `watch [tree\|board] [TASK] [--depth N]` | Redraws the tree, or the board, whenever the graph changes |

Views color task states and IDs when they print to a terminal. `--color always`
or `--color never` overrides that, and `NO_COLOR` turns color off unless you
pass `--color always`.

## Task states

A task's state comes from the graph, never from its description.

| State | Meaning |
|---|---|
| done | It's an ancestor of the goal's done node and has no conflicts |
| claimed | A jj workspace named `jeans-<change-id>` exists for it |
| blocked | A task feeding it isn't done |
| ready | None of the above |

## Config keys

`jeans init` sets these with `jj config set --repo`.

| Key | Value |
|---|---|
| `jeans.team-size` | How many developers may run at once, 3 by default. Shared by every goal |
| `jeans.integrate` | The revset for the integration node: the `mm` megamerge when there is one, and otherwise the main workspace's `@` |
| `jeans.main` | The path to the main workspace |
| `jeans.home` | The directory holding task workspaces |

## Repository layout

A goal named NAME has two bookmarks:

| Bookmark | Commit |
|---|---|
| `jeans/NAME/goal` | The goal, at the top of the task graph |
| `jeans/NAME/done` | The done node, an empty commit whose parents are the heads of the goal's finished tasks |

Workspaces go in a sibling directory of the main workspace, `<repo>.jeans`,
unless `jeans init --home DIR` says otherwise. Each task's workspace is named
`jeans-<change-id>`.
