# A run, step by step

This page follows one small goal from `jeans init` to a finished commit, with
the output `jeans` printed at each step. In a real run, the stakeholder
session and its `jeans:developer` subagents type these commands. Here they
were typed by hand, so you can see what each role does and how the graph
changes. The [reference](reference.md) covers each command in full, and
[How jeans works](explanation.md) covers why.

The run started in an empty repository made with `jj git init`. Task IDs
below are cut to eight characters, workspace paths are shortened, and
`jj log` output is trimmed to IDs, bookmarks, and descriptions.

## The stakeholder sets the goal

The stakeholder creates the goal, with its acceptance criteria in the body,
and adds two coarse tasks:

```bash
jeans init "Temperature converter CLI" --goal temps --team 2 -m '- `./temps 100 C` prints `212.0 F`
- `./temps 32 F` prints `0.0 C`
- An unknown unit exits 1 with a message'
jeans add "Parse arguments" -m 'Turn `temps VALUE UNIT` into a number and a unit; reject bad input.'
jeans add "Convert units" -m "Celsius to Fahrenheit and back, with tests."
```

Each task is an empty commit and a parent of the goal. Both tasks are ready,
because nothing feeds them:

```text
$ jeans log
◇    pplqmnkk [blocked] Temperature converter CLI
├─╮
│ ◇  klrsskpt [ready] Convert units
◇ │  uvqrkzsx [ready] Parse arguments
├─╯
◆  zzzzzzzz
```

`jj log` also shows the done node. `jeans init` made it under the main
workspace's `@` and bookmarked it `jeans/temps/done`:

```text
@  nrxukptn (empty) (no description set)
◇  xwxsoqrm jeans/temps/done (empty) Finished tasks for: Temperature converter CLI
│ ◇    pplqmnkk jeans/temps/goal (empty) Temperature converter CLI
│ ├─╮
│ │ ◇  klrsskpt (empty) Convert units
├───╯
│ ◇  uvqrkzsx (empty) Parse arguments
├─╯
◆  zzzzzzzz root()
```

## The stakeholder hands out both tasks

The team size is 2, so the stakeholder claims both ready tasks. Each claim
creates a jj workspace and prints its path, which the stakeholder passes to a
developer:

```text
$ jeans claim uvqrkzsx
~/.local/state/jeans/.../uvqrkzsxolroqtwmyynsoolotpsulmrn
$ jeans claim klrsskpt
~/.local/state/jeans/.../klrsskptuqxokrprxmtquwtpqkqolkml
$ jeans board
READY (0)

CLAIMED (2)
  klrsskpt Convert units
  uvqrkzsx Parse arguments

BLOCKED (1)
  pplqmnkk Temperature converter CLI

DONE (0)
```

## One developer finishes, the other splits

The developer on "Parse arguments" writes `args.rb` in its workspace and
finishes the task. `jeans done` squashes the work into the task commit, puts
the message above the original spec, and removes the workspace:

```bash
jeans done uvqrkzsx -m "Parse temps arguments"
```

The developer on "Convert units" decides the task is two pieces of work. From
its own workspace, it adds two subtasks before its task and gives the task
back:

```bash
jeans add "Celsius to Fahrenheit" -m '`c_to_f(100)` is 212.0.' --before klrsskpt
jeans add "Fahrenheit to Celsius" -m '`f_to_c(32)` is 0.0.' --before klrsskpt
jeans release klrsskpt
```

"Convert units" is now blocked on its new subtasks, which are ready:

```text
$ jeans tree
pplqmnkk Temperature converter CLI [blocked]
├── uvqrkzsx Parse temps arguments [done]
└── klrsskpt Convert units [blocked]
    ├── zmlnqppz Celsius to Fahrenheit [ready]
    └── swlyqkzm Fahrenheit to Celsius [ready]
```

The main workspace already holds `args.rb`, because the done node moved onto
the finished task.

## Work moves up the tree

The stakeholder claims both subtasks, and their developers write `c_to_f.rb`
and `f_to_c.rb` and finish them. That makes "Convert units" ready again. Its
next developer starts from a workspace holding both converters, adds the
`temps` script that ties them together, and finishes the task:

```bash
jeans done klrsskpt -m "Add the temps command"
```

The workspace didn't hold `args.rb`. The subtasks were added before "Parse
arguments" finished, so they don't build on it, and the parser and the
`temps` script that needs it first meet in the goal. Only the goal remains. The tree collapses finished subtrees to a count:

```text
$ jeans tree
pplqmnkk Temperature converter CLI [ready]
├── uvqrkzsx Parse temps arguments [done]
└── klrsskpt Add the temps command [done] (+2 done)
```

## The stakeholder accepts the goal

The stakeholder claims the goal and checks each acceptance criterion in the
goal's workspace by running the program, not by reading the code:

```text
$ ./temps 100 C
212.0 F
$ ./temps 32 F
0.0 C
$ ./temps 5 K; echo "exit $?"
unknown unit: K
exit 1
```

Every criterion passes, so the stakeholder finishes the goal:

```bash
jeans done pplqmnkk -m 'Add a temperature converter CLI

`temps VALUE UNIT` converts between Celsius and Fahrenheit.'
```

That removes the done node and both `jeans/temps/` bookmarks. The goal is
now an ordinary merge commit under `@`, and the graph below it is the work
breakdown:

```text
@  nrxukptn (empty) (no description set)
○    pplqmnkk (empty) Add a temperature converter CLI
├─╮
│ ○    klrsskpt Add the temps command
│ ├─╮
│ │ ○  swlyqkzm Convert Fahrenheit to Celsius
│ ○ │  zmlnqppz Convert Celsius to Fahrenheit
│ ├─╯
○ │  uvqrkzsx Parse temps arguments
├─╯
◆  zzzzzzzz root()
```

Every finished task keeps its spec under a `Task:` line, so the goal's
description ends with the acceptance criteria it was checked against:

```text
Add a temperature converter CLI

`temps VALUE UNIT` converts between Celsius and Fahrenheit.

Task: Temperature converter CLI

  - `./temps 100 C` prints `212.0 F`
  - `./temps 32 F` prints `0.0 C`
  - An unknown unit exits 1 with a message
```
