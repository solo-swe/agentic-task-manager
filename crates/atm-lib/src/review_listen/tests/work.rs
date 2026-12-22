//! What is the agent's work: which comments and decisions are about it.

use super::*;

/// ATM-600: a decision is the agent's when the review is its own or names a task it has held: the task it decides
/// (the first of its own the review names), or none for its own review of no task of its
#[test]
fn a_decision_is_about_the_agents_work_when_the_review_is_its_own_or_names_its_task() {
    let theirs = |tasks: &[&str]| {
        let mut header = review_header(Status::Approved, tasks);
        header.author = Some(Actor::from("claude:other"));
        model_of(&header)
    };
    for (decided_review, expected) in [
        (review(Status::Approved, &["ATM-2"]), Some(Some("ATM-2"))),
        (
            review(Status::Approved, &["ATM-3", "ATM-1"]),
            Some(Some("ATM-1")),
        ),
        (review(Status::Closed, &[]), Some(None)),
        (theirs(&["ATM-3"]), None),
        (theirs(&["ATM-1"]), Some(Some("ATM-1"))),
    ] {
        let got = match decision_about_my_work(&work(), &Actor::from("claude:me"), &decided_review)
        {
            Ownership::No => None,
            Ownership::About(task) => Some(task.map(|t| t.to_string())),
        };
        assert_eq!(
            got,
            expected.map(|t| t.map(String::from)),
            "{decided_review:?}"
        );
    }
}

/// ATM-1155: a review with a worker is its worker's alone: the agent that took it hears its comments and decisions,
/// about its task, though it never held one; the session that worked its tasks before doesn't
#[test]
fn a_taken_review_is_its_workers_alone_whatever_tasks_the_agent_held() {
    let taken = |worker: &str, tasks: &[&str]| {
        let mut r = review(Status::Waiting, tasks);
        let take = r.data().taken_by(&Actor::from(worker), r.data().updated);
        r.data_mut().worker = Some(take);
        r
    };
    // Taken over by the agent: a task it never held (ATM-3) is about that task
    let mine = taken("claude:me", &["ATM-3"]);
    assert_eq!(about(&mine, &by_hakan(Some("src/x.rs"), "x")), "ATM-3");
    let decided = |review: &ReviewModel| match decision_about_my_work(
        &work(),
        &Actor::from("claude:me"),
        review,
    ) {
        Ownership::No => None,
        Ownership::About(task) => Some(task.map(|t| t.to_string())),
    };
    assert_eq!(decided(&mine), Some(Some("ATM-3".into())));
    // Taken by another: not the agent's, though it held ATM-1 and opened the review
    let theirs = taken("claude:other", &["ATM-1"]);
    assert_eq!(about(&theirs, &by_hakan(Some("src/a.rs"), "x")), NOT_MINE);
    assert_eq!(decided(&theirs), None);
}

/// The agent's work as atm's records have it: the task it holds, each task it has held with its declared files and its
/// commit's (asked of git once, then kept by the runtime's watch store, ATM-708), every other task's declared files, and its
/// working copy's changes
#[test]
fn the_agents_work_is_its_tasks_and_their_commits_files_learned_once_and_its_copys_changes() {
    use super::super::work::work_of;
    use crate::reviews::test_support::{AGENT, NOW, project_on_in, tasks};
    use crate::runtime::MemoryRuntime;
    use atm_vcs::fake::{FakeRepository, id};
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("src/a.rs", Some(b"a\n"))]);
    repo.commit_on_head("c1", "feat(T-1): c1", &[("src/b.rs", Some(b"b\n"))]);
    repo.file("src/dirty.rs").data = b"x\n".to_vec();
    let c1 = id("c1").to_string();
    let list = tasks(&[
        serde_json::json!({"id": "T-1", "name": "a", "type": "feature", "status": "in_progress",
            "started_by": AGENT, "commit": c1, "files": ["src/a.rs"]}),
        // A commit git doesn't have: its declared files only, those its text mentions among them
        serde_json::json!({"id": "T-2", "name": "b", "type": "feature", "status": "done",
            "completed_by": AGENT, "commit": "abc1234", "description": "Change `src/e.rs`."}),
        serde_json::json!({"id": "T-3", "name": "c", "type": "feature", "status": "todo", "files": ["docs/"],
            "notes": [{"kind": "note", "text": "And [this](ui/f.ts)."}]}),
        // One without an ID: no review can name it
        serde_json::json!({"name": "d", "type": "feature", "status": "todo", "files": ["d/"]}),
    ]);
    // One atm's: what one project's look keeps, the next one reads
    let runtime = MemoryRuntime::default().at_iso(NOW);
    let project = project_on_in(&list, AGENT, repo.handle(), runtime.clone());
    let named = |work: &[(atm_common::TaskHandle, Vec<String>)]| -> Vec<(String, Vec<String>)> {
        work.iter()
            .map(|(key, files)| (key.to_string(), files.clone()))
            .collect()
    };
    let work = work_of(&project, &Actor::from(AGENT));
    assert_eq!(work.held.map(|k| k.to_string()).as_deref(), Some("T-1"));
    assert_eq!(
        named(&work.tasks),
        [
            ("T-1".into(), files(&["src/a.rs", "src/b.rs"])),
            ("T-2".into(), files(&["src/e.rs"]))
        ]
    );
    assert_eq!(
        named(&work.others),
        [("T-3".into(), files(&["docs/", "ui/f.ts"]))]
    );
    assert!(
        work.uncommitted.contains(&"src/dirty.rs".to_owned()),
        "{:?}",
        work.uncommitted
    );
    // What git said of the commit is kept: another look reads it there, git not asked
    let kept = project.runtime().watch_store().commit_files(project.root());
    assert_eq!(kept[&c1], files(&["src/b.rs"]));
    let forgetful = project_on_in(&list, AGENT, FakeRepository::default().handle(), runtime);
    let again = work_of(&forgetful, &Actor::from(AGENT));
    assert_eq!(named(&again.tasks)[0].1, files(&["src/a.rs", "src/b.rs"]));
}

#[test]
fn a_file_is_touched_when_named_or_under_a_folder_named() {
    let list = files(&["src/a.rs", "docs/"]);
    for (path, expected) in [
        ("src/a.rs", true),
        ("docs/x.md", true),
        ("docs/deep/y.md", true),
        ("src/a.rs.bak", false),
        ("src/", false),
        ("docs", false),
        ("other.rs", false),
    ] {
        assert_eq!(touches(&list, path), expected, "{path}");
    }
    assert!(!touches(&[], "a"));
}

// ATM-624: where a watch was, kept for the next

#[test]
fn a_live_review_is_the_agents_about_the_task_that_touched_the_file_else_the_one_held() {
    let live = review(Status::Live, &[]);
    for (path, task) in [
        (Some("src/a.rs"), "ATM-1"),
        (Some("docs/guide.md"), "ATM-2"),
        // a file changed in its copy: the task it holds now
        (Some("src/c.rs"), "ATM-1"),
        // the review as a whole: the task held
        (None, "ATM-1"),
        // a file neither touched nor changed: about no task, still the agent's
        (Some("README.md"), NO_TASK),
    ] {
        assert_eq!(about(&live, &by_hakan(path, "x")), task, "{path:?}");
    }
}

#[test]
fn a_review_of_none_of_the_agents_tasks_isnt_its() {
    let theirs = review(Status::Waiting, &["ATM-3"]);
    assert_eq!(
        about(&theirs, &by_hakan(Some("src/a.rs"), "ATM-1")),
        NOT_MINE
    );
}

#[test]
fn a_review_of_one_of_its_tasks_alone_is_all_about_that_task() {
    let one = review(Status::ChangesRequested, &["ATM-2"]);
    for path in [Some("anything.rs"), None] {
        assert_eq!(about(&one, &by_hakan(path, "x")), "ATM-2", "{path:?}");
    }
}

#[test]
fn in_a_batch_review_a_comment_is_the_agents_by_file_by_task_named_or_by_its_own_chain() {
    let batch = review(Status::Waiting, &["ATM-1", "ATM-2", "ATM-3"]);
    for (path, body, expected) in [
        // a file its task touched
        (Some("docs/a.md"), "x", "ATM-2"),
        // a file changed in its copy, which no other named task claims: the task held
        (Some("src/c.rs"), "x", "ATM-1"),
        // a file another named task declares is that task's, even changed here
        (Some("src/b.rs"), "x", NOT_MINE),
        // its task named in the comment
        (None, "see ATM-2 again", "ATM-2"),
        (Some("other.rs"), "nothing of its", NOT_MINE),
    ] {
        assert_eq!(
            about(&batch, &by_hakan(path, body)),
            expected,
            "{path:?} {body}"
        );
    }
    // a chain it wrote in is its, about no task; a draft of its isn't written yet
    let mut own = chain(
        Some("other.rs"),
        comment("c1", "Hakan", "x"),
        vec![comment("c2", "claude:me", "y")],
    );
    assert_eq!(about(&batch, &own), NO_TASK);
    own.replies[0].content.state = CommentState::Draft;
    assert_eq!(about(&batch, &own), NOT_MINE);
}
