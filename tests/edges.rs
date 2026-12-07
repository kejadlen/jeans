//! Setup errors, odd revsets, and the
//! less common paths through done.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod support;

use support::DONE;
use support::Sandbox;
use support::ids_in;
use support::sorted;

#[test]
fn an_uninitialized_repo_says_to_run_init() {
    let s = Sandbox::bare("repo");
    let err = s.jeans_fails(["ready"]);
    assert!(err.contains("jeans.main isn't set"), "{err}");
    assert!(err.contains("run `jeans init`"), "{err}");
}

#[test]
fn init_defaults_home_to_the_state_dir() {
    let s = Sandbox::bare("repo");
    s.jeans(["init", "T", "--goal", "g", "-m", "the body"]);
    let repo = s.repo.strip_prefix("/").unwrap();
    assert!(s.tmp.join("state/jeans").join(repo).is_dir());
    assert_eq!(s.jeans(["team-size"]), "3");
    assert_eq!(s.title(r#"bookmarks(exact:"jeans/g/goal")"#), "T");
    assert_eq!(
        s.description(r#"bookmarks(exact:"jeans/g/goal")"#),
        "T\n\nthe body\n"
    );
}

#[test]
fn a_goal_from_an_older_jeans_is_refused() {
    let s = Sandbox::new();
    s.sh(["config", "set", "--repo", "jeans.workspace", "default"]);
    assert_eq!(s.ready(), std::slice::from_ref(&s.goal));

    s.sh(["bookmark", "create", "jeans-goal", "-r", "@"]);
    assert!(
        s.jeans_fails(["ready"])
            .contains("jeans-goal is a goal from an older jeans")
    );
}

#[test]
fn a_team_size_must_be_a_number() {
    let s = Sandbox::new();
    s.sh(["config", "set", "--repo", "jeans.team-size", "lots"]);
    assert!(
        s.jeans_fails(["team-size"])
            .contains("jeans.team-size is lots, not a number")
    );
}

#[test]
fn a_finished_goal_leaves_nothing_to_add_to() {
    let s = Sandbox::new();
    s.claim(&s.goal);
    s.finish(&s.goal);
    assert!(
        s.jeans_fails(["add", "A"])
            .contains("there's no goal to add to")
    );
    let err = s.jeans_fails(["ready", "--goal", "nope"]);
    assert!(err.contains("there's no goal named nope"), "{err}");
    assert!(err.contains("the goals are none"), "{err}");
}

#[test]
fn revsets_must_name_one_task() {
    let s = Sandbox::new();
    s.jeans(["add", "A"]);
    assert!(s.jeans_fails(["show", "all()"]).contains("resolves to"));
    assert!(s.jeans_fails(["show", "nope("]).contains("failed:"));
    assert!(s.jeans_fails(["show", "root()"]).contains("isn't a task"));
    assert!(s.jeans_fails(["tree", "root()"]).contains("isn't a task"));
    assert!(s.jeans_fails(["show", "@"]).contains("isn't a task"));
    assert!(
        s.jeans_fails(["log", "under"])
            .contains("log under needs TASK")
    );
    assert!(
        s.jeans_fails(["log", "path"])
            .contains("log path needs TASK")
    );
}

#[test]
fn log_views_pick_tasks_by_state() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B"]);
    s.claim(&b);

    let ids = |view: &[&str]| {
        let mut ids = ids_in(&s.jeans(view));
        ids.sort();
        ids
    };
    let mut open = vec![
        s.goal[..12].to_owned(),
        a[..12].to_owned(),
        b[..12].to_owned(),
    ];
    open.sort();
    assert_eq!(ids(&["log", "open"]), open);
    assert_eq!(ids(&["log", "claimed"]), [b[..12].to_owned()]);
    assert_eq!(ids(&["log", "done"]), Vec::<String>::new());
    // Status adds trunk, which isn't a task and gets no state.
    let status = s.jeans(["status"]);
    assert!(status.contains(&format!("{} [ready] A", &a[..12])));
    assert!(status.contains("zzzzzzzzzzzz"));
    assert!(!status.contains("zzzzzzzzzzzz ["));
}

#[test]
fn a_task_feeding_two_goals_needs_goal() {
    let s = Sandbox::new();
    let home = s.tmp.join("jeans");
    s.jeans([
        "init".as_ref(),
        "other".as_ref(),
        "--goal".as_ref(),
        "other".as_ref(),
        "--home".as_ref(),
        home.as_os_str(),
    ]);
    let a = s.jeans(["add", "A", "--goal", "thing"]);
    s.jeans(["add", "B", "--goal", "other", "--after", &a]);
    assert!(
        s.jeans_fails(["show", &a])
            .contains("feeds goals other, thing")
    );
    assert_eq!(
        s.jeans(["show", &a, "--goal", "thing"]).lines().next(),
        Some("ready")
    );
}

#[test]
fn only_a_claimed_task_can_be_released() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    assert!(
        s.jeans_fails(["release", &a])
            .contains(&format!("{a} isn't claimed"))
    );
}

#[test]
fn a_conflicted_workspace_must_be_resolved_before_finishing() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let ws = s.claim(&a);
    fs_err::write(ws.join("same.txt"), "workspace\n").unwrap();
    s.sh_in(&ws, ["status"]);

    // Rewrite the task under the workspace so its working copy conflicts.
    s.sh(["new", "--no-edit", &a, "-m", "fixup"]);
    let fixup = s.change_id(r#"description(exact:"fixup\n")"#);
    let fixup_ws = s.tmp.join("fixup");
    s.sh([
        "workspace".as_ref(),
        "add".as_ref(),
        fixup_ws.as_os_str(),
        "-r".as_ref(),
        fixup.as_ref(),
    ]);
    fs_err::write(fixup_ws.join("same.txt"), "main\n").unwrap();
    s.sh_in(&fixup_ws, ["squash", "--from", "@", "--into", &a, "-u"]);

    assert!(
        s.jeans_fails(["done", &a, "-m", "A"])
            .contains("has conflicts")
    );
}

#[test]
fn a_new_task_under_a_conflicted_resolution_adds_no_second_one() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B"]);
    let c = s.jeans(["add", "C"]);
    for task in [&a, &b] {
        fs_err::write(s.claim(task).join("same.txt"), format!("{task}\n")).unwrap();
        s.finish(task);
    }
    let resolution = s.parents(DONE);
    assert_eq!(resolution.len(), 1);

    fs_err::write(s.claim(&c).join("c.txt"), "c\n").unwrap();
    let out = s.run_in(&s.repo, ["done", &c, "-m", "C"]);
    assert!(out.status.success());
    assert!(
        !String::from_utf8(out.stderr)
            .unwrap()
            .contains("added resolution task")
    );
    let expected = sorted(vec![resolution[0].clone(), c]);
    assert_eq!(sorted(s.parents(DONE)), expected);
    assert_eq!(sorted(s.parents(&s.goal)), expected);
}

#[test]
fn finished_work_that_conflicts_with_the_checkout_is_reported() {
    let s = Sandbox::new();
    fs_err::write(s.repo.join("same.txt"), "checkout\n").unwrap();
    s.sh(["status"]);
    let a = s.jeans(["add", "A"]);
    fs_err::write(s.claim(&a).join("same.txt"), "task\n").unwrap();

    let out = s.run_in(&s.repo, ["done", &a, "-m", "A"]);
    assert!(out.status.success());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("default@ has conflicts between the finished tasks and its other parents")
    );
}

#[test]
fn a_task_left_conflicted_under_its_workspace_cant_be_done() {
    let s = Sandbox::new();
    let a = s.jeans(["add", "A"]);
    let b = s.jeans(["add", "B"]);
    for task in [&a, &b] {
        fs_err::write(s.claim(task).join("same.txt"), format!("{task}\n")).unwrap();
        s.finish(task);
    }
    let resolution = s.parents(DONE).remove(0);

    // Resolving in a commit above the task leaves the task itself conflicted.
    let ws = s.claim(&resolution);
    fs_err::write(ws.join("same.txt"), "both\n").unwrap();
    s.sh_in(&ws, ["commit", "-m", "resolve"]);
    assert!(
        s.jeans_fails(["done", &resolution, "-m", "resolve"])
            .contains(&format!("{resolution} has conflicts"))
    );
}
