# Upgrade a goal from before named goals

jeans 2026.11.24+1429 and earlier bookmark the goal `jeans-goal` and use the
main workspace's `@` as its done node. Newer versions refuse to run while
that goal exists. To move it over, pick a NAME for the goal and run the
following from the main workspace.

INTEGRATION is `bookmarks(exact:"mm")` when the repository has a megamerge,
and `default@` otherwise.

```bash
jj bookmark rename jeans-goal jeans/NAME/goal
jj new --no-edit -m 'Finished tasks for: TITLE' -B 'INTEGRATION' \
  -A 'heads(::@ & (trunk()..bookmarks(exact:"jeans/NAME/goal")))'
jj bookmark create jeans/NAME/done -r <the new commit>
jj config set --repo jeans.integrate 'INTEGRATION'
jj config unset --repo jeans.workspace
```

With no finished tasks yet, pass `-A 'trunk()'` instead. If `@` no longer
sits on the finished tasks, pass one `-A` per finished head. When INTEGRATION
is the megamerge, the finished tasks are still parents of `@` too, so rebase
`@` onto its other parents to drop them.
