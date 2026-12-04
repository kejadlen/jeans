# Watch a run from another terminal

In the repository, run:

```bash
jeans watch
```

It redraws the tree whenever the graph changes. Pass `board` to see one
section per state instead, and a task ID to narrow to part of the graph:

```bash
jeans watch board TASK
```

`watch` never snapshots the working copy, so it adds no operations of its own
to the jj log. For one-off views, see [Views](../reference.md#views).
