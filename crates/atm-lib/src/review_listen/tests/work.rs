use super::*;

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
            Ownership::No | Ownership::Never => None,
            Ownership::About(task) => Some(task.map(|t| t.to_string())),
        };
        assert_eq!(
            got,
            expected.map(|t| t.map(String::from)),
            "{decided_review:?}"
        );
    }
}

#[test]
fn a_taken_review_is_its_workers_alone_whatever_tasks_the_agent_held() {
    let taken = |worker: &str, tasks: &[&str]| {
        let mut r = review(Status::Waiting, tasks);
        let take = r.data().taken_by(&Actor::from(worker), r.data().updated);
        r.data_mut().worker = Some(take);
        r
    };
    let mine = taken("claude:me", &["ATM-3"]);
    assert_eq!(about(&mine, &by_hakan(Some("src/x.rs"), "x")), "ATM-3");
    let decided = |review: &ReviewModel| match decision_about_my_work(
        &work(),
        &Actor::from("claude:me"),
        review,
    ) {
        Ownership::No | Ownership::Never => None,
        Ownership::About(task) => Some(task.map(|t| t.to_string())),
    };
    assert_eq!(decided(&mine), Some(Some("ATM-3".into())));
    let theirs = taken("claude:other", &["ATM-1"]);
    assert_eq!(about(&theirs, &by_hakan(Some("src/a.rs"), "x")), NOT_MINE);
    assert_eq!(decided(&theirs), None);
}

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
        serde_json::json!({"id": "T-2", "name": "b", "type": "feature", "status": "done",
            "completed_by": AGENT, "commit": "abc1234", "description": "Change `src/e.rs`."}),
        serde_json::json!({"id": "T-3", "name": "c", "type": "feature", "status": "todo", "files": ["docs/"],
            "notes": [{"kind": "note", "text": "And [this](ui/f.ts)."}]}),
        serde_json::json!({"name": "d", "type": "feature", "status": "todo", "files": ["d/"]}),
    ]);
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

#[test]
fn a_live_review_is_the_agents_about_the_task_that_touched_the_file_else_the_one_held() {
    let live = review(Status::Live, &[]);
    for (path, task) in [
        (Some("src/a.rs"), "ATM-1"),
        (Some("docs/guide.md"), "ATM-2"),
        (Some("src/c.rs"), "ATM-1"),
        (None, "ATM-1"),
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
        (Some("docs/a.md"), "x", "ATM-2"),
        (Some("src/c.rs"), "x", "ATM-1"),
        (Some("src/b.rs"), "x", NOT_MINE),
        (None, "see ATM-2 again", "ATM-2"),
        (Some("other.rs"), "nothing of its", NOT_MINE),
    ] {
        assert_eq!(
            about(&batch, &by_hakan(path, body)),
            expected,
            "{path:?} {body}"
        );
    }
    let mut own = chain(
        Some("other.rs"),
        comment("c1", "Hakan", "x"),
        vec![comment("c2", "claude:me", "y")],
    );
    assert_eq!(about(&batch, &own), NO_TASK);
    own.replies[0].content.state = CommentState::Draft;
    assert_eq!(about(&batch, &own), NOT_MINE);
}

const MINE: &str = "ATM-1";
const NOT_NOW: &str = "not mine now";
const NEVER: &str = "never mine";

fn answered(author: &str, worker: Option<&str>, status: Status) -> ReviewModel {
    let mut header = review_header(status, &["ATM-1", "ATM-3"]);
    header.author = Some(Actor::from(author));
    let mut r = model_of(&header);
    if let Some(worker) = worker {
        let take = r.data().taken_by(&Actor::from(worker), r.data().updated);
        r.data_mut().worker = Some(take);
    }
    r
}

fn my_review() -> ReviewModel {
    answered("claude:me", None, Status::Waiting)
}

fn outcome(review: &ReviewModel, author: &str, path: Option<&str>) -> String {
    let said = chain(path, comment("c1", author, "x"), Vec::new());
    match comment_for_me(
        &work(),
        &Actor::from("claude:me"),
        review,
        &said,
        &said.first,
    ) {
        Ownership::No => NOT_NOW.to_string(),
        Ownership::Never => NEVER.to_string(),
        Ownership::About(task) => task.map_or_else(|| NO_TASK.into(), |t| t.to_string()),
    }
}

#[test]
fn a_persons_comment_is_mine_by_my_work_and_my_own_or_an_ended_reviews_never() {
    for (case, review, author, path, expected) in [
        ("on my file", my_review(), "Hakan", Some("src/a.rs"), MINE),
        (
            "on another's file",
            my_review(),
            "Hakan",
            Some("src/b.rs"),
            NOT_NOW,
        ),
        (
            "on a live review",
            answered("claude:me", None, Status::Live),
            "Hakan",
            Some("src/a.rs"),
            MINE,
        ),
        (
            "on an ended review",
            answered("claude:me", None, Status::Approved),
            "Hakan",
            Some("src/a.rs"),
            NEVER,
        ),
        ("my own", my_review(), "claude:me", Some("src/a.rs"), NEVER),
    ] {
        assert_eq!(outcome(&review, author, path), expected, "{case}");
    }
}

#[test]
fn another_agents_comment_is_the_answering_agents_alone_wherever_it_is_and_waits_otherwise() {
    let mine = my_review;
    let by = answered;
    for (case, review, author, path, expected) in [
        (
            "an agent, on my file",
            mine(),
            "claude:rev",
            Some("src/a.rs"),
            MINE,
        ),
        (
            "an agent, on another's file of a review I answer",
            mine(),
            "claude:rev",
            Some("src/b.rs"),
            NO_TASK,
        ),
        (
            "an agent, on the whole review I answer",
            mine(),
            "claude:rev",
            None,
            NO_TASK,
        ),
        (
            "an agent, on one I work",
            by("claude:other", Some("claude:me"), Status::Waiting),
            "claude:rev",
            Some("src/a.rs"),
            MINE,
        ),
        (
            "an agent, on one another works",
            by("claude:me", Some("claude:other"), Status::Waiting),
            "claude:rev",
            Some("src/a.rs"),
            NOT_NOW,
        ),
        (
            "an agent, on another's review",
            by("claude:other", None, Status::Waiting),
            "claude:rev",
            Some("src/a.rs"),
            NOT_NOW,
        ),
        (
            "an agent, on a live review",
            by("claude:me", None, Status::Live),
            "claude:rev",
            Some("src/a.rs"),
            NOT_NOW,
        ),
    ] {
        assert_eq!(outcome(&review, author, path), expected, "{case}");
    }
}
