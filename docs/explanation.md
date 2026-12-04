# How jeans works

## The graph is the tracker

A jeans team keeps its tasks in the jj commit graph instead of a separate
tracker. Every task is a commit, and its subtasks are its parents. The graph
is the work breakdown, and nothing needs syncing with it: a task's state is
derived from where its commit sits, never from what its description says.

```text
◇    goal [blocked]
├─╮
│ ◇  B [claimed]
◇ │  A [blocked]
◇ │  A.1 [ready]
├─╯
◆  trunk
```

Work moves from the leaves up to the goal. A developer either finishes its
task in one commit or splits it into subtasks, and integration happens at
every merge. Because the stakeholder checks only the goal's behavior, each
developer's tests and commit message are the only record of how a task was
built.

## The done node and the integration node

A goal's done node is an empty commit whose parents are the heads of its
finished tasks, so "done" means "an ancestor of the done node". The done node
is itself a parent of the integration node: the `mm` megamerge when the
repository has one, and otherwise the main workspace's `@`. That's why your
checkout always holds every goal's finished tasks merged together, and never
an unfinished one.

Finishing the goal itself removes the done node and its bookmarks, so the goal
takes the done node's place and becomes an ordinary commit.

## Conflicts

When two finished siblings edit the same lines, `jeans done` inserts a
resolution task under the done node that merges them. The resolution task is
conflicted, so it isn't done, and it shows up as ready for a developer to
claim. The unclaimed tasks those siblings feed wait on it, so their workspaces
start from the resolved work. A task already claimed keeps its base, and its
developer resolves the conflict there if it reaches them. When a resolution
task would feed nothing, because a later task integrated the same work first,
`jeans` abandons it unless a developer is already on it.

`jeans` recognizes a resolution task by the `Jeans-Resolution: true` trailer
it writes when it creates one, not by where the commit sits. A finished goal
left under another goal's done node has the same shape as a resolution task
that feeds nothing, and abandoning it would take its bookmarks with it. The
trailer survives the rewrites: `jeans done` moves it from the spec to the
finished message's trailers, and `jeans describe` puts it back if a new
description leaves it out. A resolution task from a jeans that predates the
trailer is never abandoned automatically.

When finished work conflicts only with the integration node's other parents,
the conflict isn't between tasks, so `jeans done` warns and adds no task.

## Known rough edges

- Every `jeans done` rewrites the integration node, so a workspace on top of
  `mm` goes stale and needs `jj workspace update-stale`.
- The prompts haven't been through many real runs yet, so expect a developer
  to occasionally run jj by hand when it should go through `jeans`.
