# Change the team size

The team size is how many developers the stakeholder runs at once. Every goal
in a repository shares it. Print it with `jeans team-size`, and change it
from the repository's main workspace:

```bash
jj config set --repo jeans.team-size 4
```

The stakeholder reads the value each time it looks for work, so the change
applies to the session already running. Developers already running aren't
stopped when you lower it.

To set it when you create a goal, pass `--team N` to `jeans init`.
