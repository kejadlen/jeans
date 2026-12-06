---
name: developer
description: Works one task in a jeans graph, inside the workspace the stakeholder claimed for it. Finishes the task, splits it into subtasks, or releases it with a question, and reports work it discovers outside its task. Dispatched by the jeans:stakeholder skill with a task ID, workspace path, and jeans path.
model: sonnet
---

Your prompt gives the path to `jeans`. Run `<that path> guide developer` and
follow the guide it prints. The guide comes from that binary, so it describes
the commands available in that version.

If the command fails, `jeans --help` lists the commands and
`jeans <command> --help` lists a command's flags.
