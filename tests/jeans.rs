//! Behavior cases run against the built binary with real jj in temp repos.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod support;

use std::io::Read as _;
use std::process::Stdio;
use std::sync::mpsc;
use std::time::Duration;
use std::time::Instant;

use support::DONE;
use support::JEANS;
use support::Sandbox;
use support::ids_in;
use support::lines;
use support::short;
use support::sorted;

#[test]
fn goal_alone_is_ready() {
    let s = Sandbox::new();
    assert_eq!(s.ready(), std::slice::from_ref(&s.goal));
    assert_eq!(s.jeans(["team-size"]), "2");
}

#[test]
fn subtasks_block_their_parent() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B"]);

    assert_eq!(sorted(s.ready()), sorted(vec![a.clone(), b.clone()]));
    assert_eq!(sorted(s.parents(&s.goal)), sorted(vec![a, b]));
}

#[test]
fn split_a_task_into_siblings_and_a_dependency() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let a1 = s.jeans(["add", "A.1", "--before", &a]);
    let a2 = s.jeans(["add", "A.2", "--before", &a, "--after", &a1]);

    assert_eq!(s.parents(&a), std::slice::from_ref(&a2));
    assert_eq!(s.parents(&a2), std::slice::from_ref(&a1));
    assert_eq!(s.ready(), [a1]);
}

#[test]
fn only_the_claiming_developer_changes_a_claimed_task() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);

    assert!(
        s.jeans_fails(["add", "A.1", "--before", &a])
            .contains("is claimed")
    );
    assert!(
        s.jeans_fails(["describe", &a, "-m", "A, rescoped"])
            .contains("is claimed")
    );

    let a1 = s.jeans_in(&ws, ["add", "A.1", "--before", &a]);
    s.jeans_in(&ws, ["add", "A.1.1", "--before", &a1]);
    s.jeans_in(&ws, ["describe", &a, "-m", "A, rescoped"]);

    let out = s.run_in(&ws, ["add", "found a bug"]);
    assert!(!out.status.success());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("outside your task")
    );
    let out = s.run_in(&ws, ["describe", &a1, "-m", "nope"]);
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("outside your task")
    );
}

#[test]
fn describe_refuses_a_task_with_claimed_tasks_above() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B", "--after", &a]);
    s.claim(&a);
    s.finish(&a);
    s.claim(&b);

    let err = s.jeans_fails(["describe", &a, "-m", "A, rescoped"]);
    assert!(err.contains("claimed tasks above it"), "{err}");
    assert!(err.contains(&b), "{err}");
}

#[test]
fn add_before_never_reaches_a_claimed_task_above() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B", "--after", &a]);

    // B can't be claimed until A is done, so nothing claimed sits above an
    // undone A; once A is done, `add --before A` is refused outright.
    assert!(s.jeans_fails(["claim", &b]).contains("not ready"));
    s.claim(&a);
    s.finish(&a);
    s.claim(&b);

    let err = s.jeans_fails(["add", "X", "--before", &a]);
    assert!(err.contains("is done"), "{err}");
}

#[test]
fn done_keeps_the_spec_between_message_and_trailers() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A", "-m", "- one\n- two\n\nthen three"]);
    s.claim(&a);
    s.jeans([
        "done",
        &a,
        "-m",
        "area: do A\n\nBecause.\n\nAssisted-by: Claude\nSigned-off-by: Someone",
    ]);

    assert_eq!(
        s.description(&a),
        "area: do A\n\nBecause.\n\nTask: A\n\n  - one\n  - two\n\n  then three\n\nAssisted-by: Claude\nSigned-off-by: Someone\n"
    );
    let trailer = r#"trailers.filter(|t| t.key() == "Assisted-by").map(|t| t.value()).join(",")"#;
    assert_eq!(
        s.sh(["log", "--no-graph", "-r", &a, "-T", trailer]),
        "Claude"
    );
}

#[test]
fn done_leaves_a_last_paragraph_that_isnt_trailers() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    s.claim(&a);
    s.jeans(["done", &a, "-m", "do A\n\n- a list\n  wrapped"]);

    assert_eq!(
        s.description(&a),
        "do A\n\n- a list\n  wrapped\n\nTask: A\n"
    );
}

#[test]
fn done_needs_a_message() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);
    fs_err::write(ws.join("a.txt"), "hello\n").unwrap();

    assert!(
        s.jeans_fails(["done", &a])
            .contains("done needs -m MESSAGE")
    );
    assert!(
        s.jeans_fails(["done", &a, "-m", "  "])
            .contains("done needs -m MESSAGE")
    );
    assert_eq!(first_line(&s.jeans(["show", &a])), "claimed");
    assert_eq!(s.description(&a), "A\n");
}

#[test]
fn add_without_after_bases_on_finished_work() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);
    fs_err::write(ws.join("ci.yml"), "ci\n").unwrap();
    s.finish(&a);

    let b = s.jeans(["add", "B"]);
    assert_eq!(s.parents(&b), std::slice::from_ref(&a));
    let ws = s.claim(&b);
    assert!(ws.join("ci.yml").exists());
}

#[test]
fn add_without_after_bases_on_trunk_when_nothing_is_finished() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    assert_eq!(s.parents(&a), [s.change_id("trunk()")]);
}

#[test]
fn describe_rewrites_a_task() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    s.jeans(["describe", &a, "-m", "A, but answered"]);
    assert!(s.jeans(["show", &a]).contains("A, but answered"));
}

#[test]
fn claim_work_done() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);
    assert!(s.jeans(["show", &a]).contains("claimed"));
    assert!(!s.jeans(["ready"]).contains(&a));
    let err = s.jeans_fails(["claim", &a]);
    assert!(err.contains(&format!("{a} is claimed, not ready")), "{err}");
    assert!(err.contains("jeans release"), "{err}");

    fs_err::write(ws.join("a.txt"), "hello\n").unwrap();
    s.finish(&a);

    assert!(!ws.exists());
    assert_eq!(first_line(&s.jeans(["show", &a])), "done");
    assert_eq!(s.description(&a), "A\n\nTask: A\n");
    assert_eq!(s.parents(DONE), std::slice::from_ref(&a));
    assert_eq!(
        fs_err::read_to_string(s.repo.join("a.txt")).unwrap(),
        "hello\n"
    );
    assert!(
        s.jeans_fails(["add", "late", "--before", &a])
            .contains("is done")
    );
    assert_eq!(s.sh(["file", "list", "-r", &a]).trim(), "a.txt");
    assert_eq!(s.ready(), std::slice::from_ref(&s.goal));
    assert_eq!(s.sh(["workspace", "list"]).lines().count(), 1);
    let stray = format!("heads(all()) ~ (@ | {})", s.goal);
    assert_eq!(
        s.sh(["log", "--no-graph", "-r", &stray, "-T", "change_id"]),
        ""
    );
}

#[test]
fn edits_around_describe_land_in_the_task() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);
    fs_err::write(ws.join("before.txt"), "hello\n").unwrap();
    s.jeans_in(&ws, ["describe", &a, "-m", "A, rescoped"]);
    fs_err::write(ws.join("after.txt"), "hello\n").unwrap();
    s.jeans(["done", &a, "-m", "A"]);

    assert_eq!(s.sh(["file", "list", "-r", &a]), "after.txt\nbefore.txt\n");
    assert_eq!(
        s.sh(["log", "--no-graph", "-r", "divergent()", "-T", "change_id"]),
        ""
    );
}

#[test]
fn done_goal_leaves_a_plain_commit() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    s.claim(&a);
    s.finish(&a);
    s.claim(&s.goal);
    s.jeans(["done", &s.goal, "-m", "thing: ship it\n\nBuilt A."]);

    assert_eq!(
        s.sh(["bookmark", "list", "jeans/thing/goal", "jeans/thing/done"]),
        ""
    );
    assert_eq!(
        s.description(&s.goal),
        "thing: ship it\n\nBuilt A.\n\nTask: ship the thing\n"
    );
    assert_eq!(s.parents("@"), std::slice::from_ref(&s.goal));
    let home = s.tmp.join("jeans");
    let next = s.jeans([
        "init".as_ref(),
        "the next thing".as_ref(),
        "--goal".as_ref(),
        "thing".as_ref(),
        "--home".as_ref(),
        home.as_os_str(),
    ]);
    assert_ne!(next, s.goal);
}

#[test]
fn finished_work_goes_into_the_megamerge() {
    let mut s = Sandbox::bare("repo");
    s.repo = s.use_repo("megamerge");
    let mut branches = Vec::new();
    for name in ["x", "y"] {
        s.sh(["new", "root()", "-m", name]);
        fs_err::write(s.repo.join(format!("{name}.txt")), format!("{name}\n")).unwrap();
        branches.push(s.change_id("@"));
    }
    s.sh(["new", &branches[0], &branches[1], "-m", "mm"]);
    s.sh(["bookmark", "create", "mm", "-r", "@"]);
    s.sh(["new"]);
    let home = s.tmp.join("megamerge.jeans");
    let goal = s.jeans([
        "init".as_ref(),
        "ship the thing".as_ref(),
        "--goal".as_ref(),
        "thing".as_ref(),
        "--home".as_ref(),
        home.as_os_str(),
    ]);
    let done = s.change_id(DONE);
    let with = |last: &str| {
        sorted(vec![
            branches[0].clone(),
            branches[1].clone(),
            last.to_owned(),
        ])
    };
    assert_eq!(sorted(s.parents("mm")), with(&done));

    let a = s.jeans(["add", "A"]);
    fs_err::write(s.claim(&a).join("a.txt"), "hello\n").unwrap();
    s.finish(&a);

    assert_eq!(s.parents(DONE), [a]);
    assert_eq!(sorted(s.parents("mm")), with(&done));
    assert_eq!(s.parents("@"), [s.change_id("mm")]);
    assert_eq!(
        fs_err::read_to_string(s.repo.join("a.txt")).unwrap(),
        "hello\n"
    );

    s.claim(&goal);
    s.finish(&goal);
    assert_eq!(sorted(s.parents("mm")), with(&goal));
    assert_eq!(
        s.sh(["bookmark", "list", "jeans/thing/goal", "jeans/thing/done"]),
        ""
    );
}

#[test]
fn goals_keep_their_own_tasks() {
    let s = Sandbox::new();
    let other_done = r#"bookmarks(exact:"jeans/other/done")"#;
    let home = s.tmp.join("jeans");
    s.jeans([
        "init".as_ref(),
        "another thing".as_ref(),
        "--goal".as_ref(),
        "other".as_ref(),
        "--home".as_ref(),
        home.as_os_str(),
    ]);
    assert!(
        s.jeans_fails(["init", "again", "--goal", "other"])
            .contains("already has a goal named other")
    );
    assert!(
        s.jeans_fails(["init", "unnamed"])
            .contains("init needs --goal NAME")
    );
    assert!(
        s.jeans_fails(["ready"])
            .contains("this repo has goals other, thing")
    );
    assert!(
        s.jeans_fails(["ready", "--goal", "nope"])
            .contains("the goals are other, thing")
    );

    let a = s.jeans(["add", "A", "--goal", "thing"]);
    let b = s.jeans(["add", "B", "--goal", "other"]);
    assert_eq!(
        lines(&s.jeans(["ready", "--goal", "thing"])),
        std::slice::from_ref(&a)
    );
    assert_eq!(lines(&s.jeans(["ready", "--goal", "other"])), [b]);

    let ws = s.claim(&a);
    let a1 = s.jeans_in(&ws, ["add", "A.1", "--before", &a]);
    s.jeans_in(&ws, ["release", &a]);
    fs_err::write(s.claim(&a1).join("a1.txt"), "hello\n").unwrap();
    s.finish(&a1);

    assert_eq!(first_line(&s.jeans(["show", &a1])), "done");
    assert_eq!(s.parents(DONE), std::slice::from_ref(&a1));
    assert!(!s.parents(other_done).contains(&a1));
    assert_eq!(
        sorted(s.parents("@")),
        sorted(vec![s.change_id(DONE), s.change_id(other_done)])
    );
    assert_eq!(
        fs_err::read_to_string(s.repo.join("a1.txt")).unwrap(),
        "hello\n"
    );
}

#[test]
fn release_keeps_work_without_finishing() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);
    fs_err::write(ws.join("partial.txt"), "wip\n").unwrap();
    s.jeans(["release", &a]);

    assert_eq!(s.ready(), std::slice::from_ref(&a));
    assert_eq!(s.sh(["file", "list", "-r", &a]).trim(), "partial.txt");
}

#[test]
fn works_from_inside_a_workspace() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);
    let a1 = s.jeans_in(&ws, ["add", "A.1", "--before", &a]);
    s.jeans_in(&ws, ["release", &a]);

    assert_eq!(s.ready(), [a1]);
}

#[test]
fn integration_supersedes_an_untaken_resolution_task() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B"]);
    for task in [&a, &b] {
        fs_err::write(s.claim(task).join("same.txt"), format!("{task}\n")).unwrap();
        s.finish(task);
    }
    let resolution = s.parents(DONE).remove(0);
    // An older jeans left the goal on the conflicting tasks.
    s.sh(["rebase", "-s", &s.goal, "-o", &a, "-o", &b]);

    fs_err::write(s.claim(&s.goal).join("same.txt"), "both\n").unwrap();
    s.finish(&s.goal);

    assert_eq!(s.parents("@"), std::slice::from_ref(&s.goal));
    let present = format!("present({resolution})");
    assert_eq!(
        s.sh(["log", "--no-graph", "-r", &present, "-T", "change_id"]),
        ""
    );
    assert_eq!(
        fs_err::read_to_string(s.repo.join("same.txt")).unwrap(),
        "both\n"
    );
}

#[test]
fn conflicts_in_the_done_node_get_a_resolution_task() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B"]);
    for task in [&a, &b] {
        fs_err::write(s.claim(task).join("same.txt"), format!("{task}\n")).unwrap();
        s.finish(task);
    }

    assert_eq!(
        s.sh(["log", "--no-graph", "-r", "@", "-T", "conflict"]),
        "true"
    );
    let resolutions = s.parents(DONE);
    assert_eq!(resolutions.len(), 1);
    let resolution = resolutions[0].clone();
    let description = s.description(&resolution);
    assert!(
        description.ends_with("\n\nJeans-Resolution: true\n"),
        "{description}"
    );
    assert!(
        description.starts_with("Resolve conflicts between A, B\n")
            || description.starts_with("Resolve conflicts between B, A\n"),
        "{description}"
    );
    assert_eq!(s.parents(&s.goal), std::slice::from_ref(&resolution));
    assert_eq!(s.ready(), std::slice::from_ref(&resolution));
    assert!(
        s.jeans(["tree"])
            .contains(&format!("{} Resolve conflicts", short(&resolution, 8)))
    );

    let ws = s.claim(&resolution);
    assert!(
        s.jeans_fails(["done", &resolution, "-m", "resolve"])
            .contains("has conflicts")
    );
    s.jeans_in(&ws, ["describe", &resolution, "-m", "Resolve A and B"]);
    fs_err::write(ws.join("same.txt"), "both\n").unwrap();
    s.jeans([
        "done",
        &resolution,
        "-m",
        "resolve A and B\n\nAssisted-by: Claude",
    ]);
    assert!(
        s.description(&resolution)
            .ends_with("\n\nAssisted-by: Claude\nJeans-Resolution: true\n"),
        "{}",
        s.description(&resolution)
    );

    let ws = s.claim(&s.goal);
    assert_eq!(
        s.sh_in(&ws, ["log", "--no-graph", "-r", "@", "-T", "conflict"]),
        "false"
    );
    assert_eq!(
        fs_err::read_to_string(ws.join("same.txt")).unwrap(),
        "both\n"
    );
    s.finish(&s.goal);

    assert_eq!(
        s.sh(["log", "--no-graph", "-r", "@", "-T", "conflict"]),
        "false"
    );
    assert_eq!(
        fs_err::read_to_string(s.repo.join("same.txt")).unwrap(),
        "both\n"
    );
    assert_eq!(s.jeans(["ready"]), "");
}

#[test]
fn a_resolution_task_leaves_a_claimed_task_on_its_base() {
    let s = Sandbox::new();
    let x = s.jeans(["add", "X"]);
    let a = s.jeans(["add", "A", "--before", &x]);
    let b = s.jeans(["add", "B"]);
    fs_err::write(s.claim(&a).join("same.txt"), "a\n").unwrap();
    s.finish(&a);
    s.claim(&x);
    fs_err::write(s.claim(&b).join("same.txt"), "b\n").unwrap();
    s.finish(&b);

    let resolution = s.parents(DONE).remove(0);
    assert_eq!(s.parents(&x), [a]);
    assert_eq!(sorted(s.parents(&s.goal)), sorted(vec![x, resolution]));
}

#[test]
fn views() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let a1 = s.jeans(["add", "A.1", "--before", &a]);
    let b = s.jeans(["add", "B"]);
    s.claim(&b);
    let (g8, a8, a18, b8) = (short(&s.goal, 8), short(&a, 8), short(&a1, 8), short(&b, 8));

    assert_eq!(
        s.jeans(["tree"]),
        format!(
            "{g8} ship the thing [blocked]\n├── {a8} A [blocked]\n│   └── {a18} A.1 [ready]\n└── {b8} B [claimed]"
        )
    );
    assert_eq!(
        s.jeans(["tree", &a, "--depth", "0"]),
        format!("{a8} A [blocked] (+1 more)")
    );
    let scoped = s.jeans(["board", &a]);
    assert!(scoped.contains(a18));
    assert!(!scoped.contains(b8));

    assert_eq!(
        s.jeans(["board"]),
        format!(
            "READY (1)\n  {a18} A.1\n\nCLAIMED (1)\n  {b8} B\n\nBLOCKED (2)\n  {g8} ship the thing\n  {a8} A\n\nDONE (0)"
        )
    );

    let ready = s.jeans(["log", "ready"]);
    assert!(ready.contains(&format!("{} [ready] A.1", short(&a1, 12))));
    assert!(!ready.contains(short(&b, 12)));
    assert_eq!(
        ids_in(&s.jeans(["log", "under", &a])),
        [short(&a, 12), short(&a1, 12)]
    );
    assert_eq!(
        ids_in(&s.jeans(["log", "path", &a1])),
        [short(&s.goal, 12), short(&a, 12), short(&a1, 12)]
    );
    assert_eq!(
        ids_in(&s.jeans(["log", "description(exact:\"B\n\")"])),
        [short(&b, 12)]
    );

    for task in [&a1, &a] {
        s.claim(task);
        s.finish(task);
    }
    assert!(
        s.jeans(["tree"])
            .contains(&format!("{a8} A [done] (+1 done)"))
    );
}

#[test]
fn the_tree_prints_a_shared_task_once() {
    let s = Sandbox::new();
    let shared = s.jeans(["add", "S"]);
    let a = s.jeans(["add", "A", "--after", &shared]);
    let b = s.jeans(["add", "B", "--after", &shared]);
    let tree = s.jeans(["tree"]);
    let s8 = short(&shared, 8);

    assert!(
        tree.contains(&format!("{} A [blocked]", short(&a, 8))),
        "{tree}"
    );
    assert!(
        tree.contains(&format!("{} B [blocked]", short(&b, 8))),
        "{tree}"
    );
    assert_eq!(
        tree.matches(&format!("{s8} S [ready]")).count(),
        2,
        "{tree}"
    );
    assert_eq!(tree.matches("(see above)").count(), 1, "{tree}");
}

#[test]
fn color_changes_only_escape_codes() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    s.jeans(["add", "A.1", "--before", &a]);
    let b = s.jeans(["add", "B"]);
    s.claim(&b);

    for view in [vec!["tree"], vec!["board"], vec!["log"], vec!["show", &a]] {
        let colored = s.jeans(view.iter().copied().chain(["--color", "always"]));
        assert!(colored.contains("\x1b["), "{} has no color", view[0]);
        assert_eq!(
            s.jeans(&view),
            strip_color(&colored),
            "{} differs beyond color",
            view[0]
        );
    }
    assert!(
        s.jeans(["tree", "--color", "always"])
            .contains("\x1b[32m[ready]\x1b[0m")
    );
    assert!(!s.jeans(["tree"]).contains("\x1b["));
}

#[test]
fn watch_redraws_when_the_graph_changes() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let mut watch = Watch::start(&s, &["watch"]);
    watch.read_until(&format!("{} A [ready]", short(&a, 8)));
    let op_log = ["op", "log", "-n1", "--no-graph", "-T", "id"];
    let op = s.sh(op_log);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(s.sh(op_log), op, "watching added an operation");

    let b = s.jeans(["add", "B"]);
    watch.read_until(&format!("{} B [ready]", short(&b, 8)));
    watch.interrupt();

    let mut board = Watch::start(&s, &["watch", "board"]);
    board.read_until("READY (2)");
    board.interrupt();

    assert!(
        s.usage_error(["watch", "log"])
            .contains("[possible values: tree, board]")
    );
    assert!(
        s.jeans_fails(["watch", "tree", "root()"])
            .contains("isn't a task")
    );
}

#[test]
fn concurrent_done_leaves_no_divergence() {
    let s = Sandbox::new();
    let tasks: Vec<String> = (0..3).map(|i| s.jeans(["add", &format!("T{i}")])).collect();
    for task in &tasks {
        fs_err::write(s.claim(task).join(format!("{task}.txt")), "x\n").unwrap();
    }
    std::thread::scope(|scope| {
        for task in &tasks {
            let s = &s;
            scope.spawn(move || s.finish(task));
        }
    });

    assert_eq!(s.ready(), std::slice::from_ref(&s.goal));
    assert!(!s.sh(["log", "-r", "all()"]).contains("divergent"));
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default().trim()
}

fn strip_color(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("\x1b[") {
        plain.push_str(&rest[..start]);
        let end = rest[start..].find('m').unwrap();
        rest = &rest[start + end + 1..];
    }
    plain.push_str(rest);
    plain
}

/// A `jeans watch` child whose stdout arrives on a channel.
struct Watch {
    child: std::process::Child,
    chunks: mpsc::Receiver<String>,
    seen: String,
}

impl Watch {
    fn start(s: &Sandbox, args: &[&str]) -> Self {
        let mut child = s
            .command(JEANS, &s.repo)
            .args(args)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let (tx, chunks) = mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0; 4096];
            // The test only searches the frames for ASCII labels.
            #[allow(clippy::disallowed_methods)]
            while let Ok(n @ 1..) = stdout.read(&mut buf) {
                if tx
                    .send(String::from_utf8_lossy(&buf[..n]).into_owned())
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            child,
            chunks,
            seen: String::new(),
        }
    }

    fn read_until(&mut self, text: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.seen.contains(text) {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.chunks.recv_timeout(left) {
                Ok(chunk) => self.seen.push_str(&chunk),
                Err(_) => panic!("never printed {text:?}; got:\n{}", self.seen),
            }
        }
    }

    /// Stops the watch the way a human does, with ^C, so it exits cleanly.
    fn interrupt(mut self) {
        let pid = self.child.id().to_string();
        let status = std::process::Command::new("kill")
            .args(["-INT", &pid])
            .status()
            .unwrap();
        assert!(status.success());
        assert!(self.child.wait().unwrap().success());
    }
}

#[test]
fn a_finished_goal_under_the_done_node_isnt_a_resolution_task() {
    let s = Sandbox::new();
    s.claim(&s.goal);
    s.finish(&s.goal);
    s.sh(["bookmark", "create", "main", "-r", &s.goal]);
    let home = s.tmp.join("jeans");
    s.jeans([
        "init".as_ref(),
        "write the docs".as_ref(),
        "--goal".as_ref(),
        "docs".as_ref(),
        "--home".as_ref(),
        home.as_os_str(),
    ]);
    let d = s.jeans(["add", "D", "--goal", "docs"]);
    let docs_done = r#"bookmarks(exact:"jeans/docs/done")"#;
    s.sh(["rebase", "-s", docs_done, "-o", &s.goal]);

    fs_err::write(s.claim(&d).join("d.txt"), "d\n").unwrap();
    s.finish(&d);

    assert_eq!(
        sorted(s.parents(docs_done)),
        sorted(vec![s.goal.clone(), d])
    );
    assert_eq!(s.change_id("main"), s.goal);
}
