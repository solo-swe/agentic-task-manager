//! A status change as one change of the store: what it returns (the task, its claim, what is ready, the archive hint,
//! a task stranded in a closed sprint), what it refuses, and notes on a task. Who may change a claimed task is
//! `claims`'.

use serde_json::json;

use super::change_task_status;
use super::test_support::{field, project, project_with, records, sid, tid};
use crate::state::test_support::plain;
use crate::state::{Command, SkipResolution, StatusCommand};

mod claims;

#[test]
fn start_claims_and_done_drops_the_claim_and_says_what_is_ready() {
    // Reviewed by no one (ATM-1097: the default is async), so an agent's done is done
    let mut p = project(
        &json!([
            {"id": "T-1", "status": "todo", "review": "none"},
            {"id": "T-2", "status": "todo", "dependencies": ["T-1"]},
            {"id": "T-3", "status": "todo", "dependencies": ["T-1", "T-4"]},
            {"id": "T-4", "status": "todo"},
            {"id": "T-5", "status": "done", "dependencies": ["T-1"]}
        ]),
        "claude:a",
    );
    let started = change_task_status(&mut p, &plain(Command::Start), &tid("T-1"), None).unwrap();
    assert_eq!(started.previous, Some(sid("todo")));
    assert_eq!(
        started.claim.unwrap().agent(),
        Some(&atm_common::Actor::named("claude:a"))
    );
    assert_eq!(
        started.task.started_by(),
        Some(&atm_common::Actor::named("claude:a"))
    );
    assert_eq!(started.view.unwrap().task.id(), Some(&tid("T-1")));
    assert!(records(&p, "claims").contains_key("T-1"));

    let ok = StatusCommand::Done {
        note: Some("ok".try_into().unwrap()),
        commit: None,
    };
    let done = change_task_status(&mut p, &ok, &tid("T-1"), None).unwrap();
    assert_eq!(done.claim, None);
    // Only the to-do tasks with nothing else to wait for
    assert_eq!(done.unblocked, ["T-2"]);
    assert!(!records(&p, "claims").contains_key("T-1"));
    assert!(records(&p, "completed").contains_key("T-1"));
    assert_eq!(field(&p, "T-1", "status"), json!("done"));
}

/// ATM-900: a start and a done record the person the working copy commits as, beside who ran them (an agent's
/// session, or the person in a terminal); none without a user, and no other change records one
#[test]
fn start_and_done_record_the_working_copys_user_as_the_person() {
    use super::test_support::project_of_user;
    use atm_common::Person;
    let ana = Person::of("Ana Lima", Some("ana@example.com"));
    let tasks =
        json!([{"id": "T-1", "status": "todo", "review": "none"}, {"id": "T-2", "status": "todo"}]);
    let ok = StatusCommand::Done {
        note: None,
        commit: None,
    };
    for actor in ["claude:a", "Ana Lima"] {
        let mut p = project_of_user(&tasks, actor, ana.clone());
        let started =
            change_task_status(&mut p, &plain(Command::Start), &tid("T-1"), None).unwrap();
        assert_eq!(started.task.started_by_person(), ana.as_ref(), "{actor}");
        assert_eq!(started.task.started_by().unwrap().to_string(), actor);
        assert_eq!(started.task.completed_by_person(), None);
        let done = change_task_status(&mut p, &ok, &tid("T-1"), None).unwrap();
        assert_eq!(done.task.completed_by_person(), ana.as_ref(), "{actor}");
        assert_eq!(
            field(&p, "T-1", "completed_by_person"),
            json!({"name": "Ana Lima", "email": "ana@example.com"})
        );
        // Another command records no one
        change_task_status(&mut p, &plain(Command::Start), &tid("T-2"), None).unwrap();
        let released = change_task_status(&mut p, &plain(Command::Release), &tid("T-2"), None);
        let released = released.unwrap().task;
        assert_eq!(
            released.started_by_person(),
            None,
            "the attempt's person goes with it"
        );
    }
    let mut nobody = project_of_user(&tasks, "claude:a", None);
    let started = change_task_status(&mut nobody, &plain(Command::Start), &tid("T-1"), None);
    let started = started.unwrap().task;
    assert_eq!(started.started_by_person(), None);
    assert_eq!(started.started_by().unwrap().to_string(), "claude:a");
    let done = change_task_status(&mut nobody, &ok, &tid("T-1"), None).unwrap();
    assert_eq!(done.task.completed_by_person(), None);
    assert_eq!(field(&nobody, "T-1", "completed_by_person"), json!(null));
}

/// ATM-770, in a project in memory (ATM-929: it keeps its reviews in a store of its own): an agent's move to review
/// waits on a code review; a person's doesn't
#[test]
fn an_agent_moves_a_task_to_review_only_with_a_code_review_it_waits_on() {
    use crate::reviews::Status;
    use crate::reviews::test_support::new_review;
    let tasks =
        json!([{"id": "T-1", "status": "in_progress"}, {"id": "T-2", "status": "in_progress"}]);
    let mut agent = project(&tasks, "claude:a");
    let review = plain(Command::Review);
    let refused = change_task_status(&mut agent, &review, &tid("T-1"), None).unwrap_err();
    assert!(
        matches!(refused, atm_common::Error::Refused(_)),
        "{refused}"
    );
    assert!(
        refused
            .to_string()
            .starts_with("T-1 is reviewed through a code review"),
        "{refused}"
    );
    assert_eq!(
        field(&agent, "T-1", "status"),
        json!("in_progress"),
        "nothing changed"
    );
    // A review waiting on it, in the project's review store: the move is made
    crate::reviews::test_support::open(
        &agent,
        new_review(&["T-1"], Status::Waiting, Some("claude:a")),
        &crate::reviews::test_support::round("claude:a"),
    );
    change_task_status(&mut agent, &review, &tid("T-1"), None).unwrap();
    assert_eq!(field(&agent, "T-1", "status"), json!("in_review"));
    // A person may ask without one
    let mut person = project(&tasks, "hakan");
    change_task_status(&mut person, &review, &tid("T-2"), None).unwrap();
    assert_eq!(field(&person, "T-2", "status"), json!("in_review"));
}

#[test]
fn a_change_other_than_done_makes_nothing_ready() {
    let mut p = project(
        &json!([{"id": "T-1", "status": "in_progress"}, {"id": "T-2", "status": "todo", "dependencies": ["T-1"]}]),
        "hakan",
    );
    let released = change_task_status(&mut p, &plain(Command::Release), &tid("T-1"), None).unwrap();
    assert_eq!(released.unblocked, Vec::<atm_common::TaskId>::new());
    assert_eq!(released.hint, None);
}

#[test]
fn an_unknown_task_is_refused_and_an_archived_one_named_so() {
    let mut p = project_with(
        &json!([]),
        &json!([{"id": "T-0", "status": "done"}]),
        &json!({}),
        &json!({}),
        "hakan",
        "main",
    );
    assert_eq!(
        change_task_status(&mut p, &plain(Command::Start), &tid("T-9"), None)
            .unwrap_err()
            .to_string(),
        "no task T-9"
    );
    let archived = change_task_status(&mut p, &plain(Command::Reopen), &tid("T-0"), None)
        .unwrap_err()
        .to_string();
    assert!(
        archived.contains("T-0") && archived.contains("archive"),
        "{archived}"
    );
}

#[test]
fn a_duplicate_of_a_task_that_doesnt_exist_is_refused() {
    let mut p = project_with(
        &json!([{"id": "T-1", "status": "todo"}, {"id": "T-2", "status": "todo"}]),
        &json!([{"id": "T-0", "status": "done"}]),
        &json!({}),
        &json!({}),
        "hakan",
        "main",
    );
    let duplicate_of = |of: &str| StatusCommand::Skip {
        resolution: SkipResolution::Duplicate { of: Some(tid(of)) },
        reason: Some("the same".try_into().unwrap()),
    };
    assert_eq!(
        change_task_status(&mut p, &duplicate_of("T-9"), &tid("T-1"), None)
            .unwrap_err()
            .to_string(),
        "T-1 can't be a duplicate of T-9, which doesn't exist"
    );
    assert_eq!(field(&p, "T-1", "status"), json!("todo"));
    // Of another task here, or an archived one
    change_task_status(&mut p, &duplicate_of("T-2"), &tid("T-1"), None).unwrap();
    change_task_status(&mut p, &duplicate_of("T-0"), &tid("T-2"), None).unwrap();
    assert_eq!(field(&p, "T-2", "duplicate_of"), json!("T-0"));
}

#[test]
fn a_task_reopened_in_a_closed_sprint_says_how_to_take_it_out() {
    let meta =
        json!({"sprints": [{"id": "Old", "state": "closed"}, {"id": "Now", "state": "active"}]});
    let mut p = project_with(
        &json!([
            {"id": "T-1", "status": "done", "sprint": "Old"},
            {"id": "T-2", "status": "done", "sprint": "Now"}
        ]),
        &json!([]),
        &meta,
        &json!({"completed": {"T-1": {"task": "T-1", "worktree": "/wt/main"}}}),
        "hakan",
        "main",
    );
    let reopened = change_task_status(&mut p, &plain(Command::Reopen), &tid("T-1"), None).unwrap();
    assert_eq!(
        reopened.stranded.as_deref(),
        Some(
            "T-1 is now open in the closed sprint 'Old', where the loop won't take it: atm sprint move T-1 --to \
             backlog (or --to active)"
        )
    );
    assert!(
        !records(&p, "completed").contains_key("T-1"),
        "not done anywhere any more"
    );
    let in_active = change_task_status(&mut p, &plain(Command::Reopen), &tid("T-2"), None).unwrap();
    assert_eq!(in_active.stranded, None);
}

#[test]
fn the_archive_hint_comes_after_done_at_most_once_a_day() {
    // Every finished task is worth archiving at once
    let meta = json!({"archive": {"threshold_tasks": 0, "keep_days": 0}});
    let tasks = json!([
        {"id": "T-0", "status": "done", "completed_at": "2026-01-01T00:00:00Z"},
        {"id": "T-1", "status": "in_progress"},
        {"id": "T-2", "status": "in_progress"},
        {"id": "T-3", "status": "in_progress"}
    ]);
    let mut p = project_with(&tasks, &json!([]), &meta, &json!({}), "hakan", "main");
    let done = plain(Command::Done);
    let first = change_task_status(&mut p, &done, &tid("T-1"), None).unwrap();
    let hint = first.hint.expect("a hint");
    assert!(hint.text.contains("atm db archive"), "{hint:?}");
    assert_eq!(records(&p, "hints")["archive"], json!("2026-05-01"));
    let again = change_task_status(&mut p, &done, &tid("T-2"), None).unwrap();
    assert_eq!(again.hint, None, "once a day");
    // Given yesterday: given again today
    let mut tasks_yesterday = project_with(
        &tasks,
        &json!([]),
        &meta,
        &json!({"hints": {"archive": "2026-04-30"}}),
        "hakan",
        "main",
    );
    assert!(
        change_task_status(&mut tasks_yesterday, &done, &tid("T-3"), None)
            .unwrap()
            .hint
            .is_some()
    );
}

/// ATM-1083: a project whose store needs no archive is never told to archive after done, nor is a hint recorded
#[test]
fn no_archive_hint_after_done_where_no_archive_is_needed() {
    let meta = json!({"archive": {"threshold_tasks": 0, "keep_days": 0}});
    let tasks = json!([
        {"id": "T-0", "status": "done", "completed_at": "2026-01-01T00:00:00Z"},
        {"id": "T-1", "status": "in_progress", "review": "none"}
    ]);
    let mut p = super::test_support::project_needing_no_archive(&tasks, &meta, "hakan");
    let done = change_task_status(&mut p, &plain(Command::Done), &tid("T-1"), None).unwrap();
    assert_eq!(done.hint, None);
    assert_eq!(records(&p, "hints").get("archive"), None);
}
