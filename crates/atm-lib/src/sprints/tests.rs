use atm_common::ReleaseId;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task")
}

/// A sprint's fields, none changed.
fn kept() -> SprintEdit {
    SprintEdit::default()
}

fn date(text: &str) -> Date {
    Date::parse(text).unwrap()
}

/// A sprint's name, as the CLI's edge parses it.
fn named(name: &str) -> SprintId {
    SprintId::parse(name).unwrap()
}

/// Every word an option can take.
const EVERY_WORD: &[SprintDestination] = &[
    SprintDestination::Backlog,
    SprintDestination::New,
    SprintDestination::Active,
    SprintDestination::Next,
];

/// Where an option sends tasks, as the CLI's edge parses it, every word taken.
fn to(text: &str) -> SprintDestination {
    SprintDestination::parse(text, EVERY_WORD).unwrap()
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn tids(ids: &[&str]) -> Vec<TaskId> {
    ids.iter().map(|id| tid(id)).collect()
}

fn list(tasks: Value) -> Vec<Task> {
    match tasks {
        Value::Array(items) => items.into_iter().map(task).collect(),
        other => panic!("not a list: {other}"),
    }
}

fn project(tasks: Value, meta: Value) -> Project {
    project_with_archive(tasks, json!([]), meta)
}

fn project_with_archive(tasks: Value, archive: Value, meta: Value) -> Project {
    let store = MemoryStore::new(
        list(tasks),
        list(archive),
        &serde_json::from_value(meta).expect("settings"),
    )
    .unwrap();
    MemoryRuntime::of(store)
        .open("p1")
        .with_actor(Some("alice".into()))
}

fn document(p: &Project) -> Value {
    serde_json::to_value(p.store().record().unwrap()).unwrap()
}

fn sprint_ids(p: &Project) -> Vec<String> {
    document(p)["meta"]["sprints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_string())
        .collect()
}

/// The refusal's message, with the store left as it was.
fn refused<T: std::fmt::Debug>(
    p: &mut Project,
    change: impl FnOnce(&mut Project) -> Result<T>,
) -> String {
    let before = document(p);
    let error = change(p).unwrap_err();
    assert_eq!(document(p), before, "a refusal changes nothing");
    error.to_string()
}

/// A collection without sprints (the inbox, ADR-019) refuses every sprint change, its items left as they were
#[test]
fn a_collection_without_sprints_refuses_them() {
    let mut inbox = project(
        json!([{"id": "T-1", "name": "An item", "status": "created", "collection": "inbox"}]),
        json!({"sprints": [{"id": "A"}]}),
    )
    .on_collection(atm_common::Collection::Inbox)
    .unwrap();
    let refusal = "the inbox has no sprints or releases";
    assert_eq!(
        refused(&mut inbox, |p| add_sprint(
            p,
            Some(&named("B")),
            &kept(),
            None
        )),
        refusal
    );
    assert_eq!(
        refused(&mut inbox, |p| start_sprint(p, &named("A"))),
        refusal
    );
    assert_eq!(
        refused(&mut inbox, |p| move_tasks(p, &tids(&["T-1"]), &to("A"))),
        refusal
    );
}

#[test]
fn a_new_sprint_without_a_name_gets_one_no_sprint_has() {
    let mut p = project(json!([]), json!({"sprints": [{"id": "A"}]}));
    let added = add_sprint(&mut p, None, &kept(), None).unwrap();
    let name = added.id().as_str();
    assert!(!name.is_empty() && name != "A", "{name}");
}

#[test]
fn a_new_sprints_name_is_unique_and_at_most_the_limit() {
    let mut p = project(json!([]), json!({"sprints": [{"id": "A"}]}));
    assert_eq!(
        refused(&mut p, |p| add_sprint(p, Some(&named("a")), &kept(), None)),
        "there is already a sprint 'A'"
    );
    assert_eq!(
        refused(&mut p, |p| add_sprint(
            p,
            Some(&named("next")),
            &kept(),
            None
        )),
        "'next' is a word atm takes for itself (backlog, new, active, next): name the sprint otherwise"
    );
    add_sprint(
        &mut p,
        Some(&named(&"x".repeat(MAX_SPRINT_NAME))),
        &kept(),
        None,
    )
    .unwrap();
}

/// The name a person gives a sprint, as the CLI's edge reads it
#[test]
fn a_sprint_name_given_is_trimmed_and_checked() {
    assert_eq!(sprint_name(" One ").unwrap(), "One");
    for (text, message) in [
        ("  ", "a sprint needs a name".to_string()),
        (
            &"x".repeat(MAX_SPRINT_NAME + 1)[..],
            "a sprint name is at most 48 characters".to_string(),
        ),
        (
            "s1;x",
            "'s1;x' is not a sprint name: ';' not allowed (letters, digits, spaces and ._-&,:()/+#)".to_string(),
        ),
        (
            "BACKLOG",
            "'BACKLOG' is a word atm takes for itself (backlog, new, active, next): name the sprint otherwise".to_string(),
        ),
    ] {
        assert_eq!(sprint_name(text).unwrap_err().to_string(), message);
    }
}

#[test]
fn a_new_sprint_goes_after_the_one_named_else_last() {
    let mut p = project(json!([]), json!({"sprints": [{"id": "A"}, {"id": "B"}]}));
    add_sprint(&mut p, Some(&named("C")), &kept(), None).unwrap();
    add_sprint(&mut p, Some(&named("A2")), &kept(), Some(&named("a"))).unwrap();
    assert_eq!(sprint_ids(&p), ["A", "A2", "B", "C"]);
    assert_eq!(
        refused(&mut p, |p| add_sprint(
            p,
            Some(&named("D")),
            &kept(),
            Some(&named("Z"))
        )),
        "no sprint 'Z' to add it after"
    );
}

#[test]
fn a_sprints_release_must_be_one_the_project_has() {
    let mut p = project(json!([]), json!({"releases": [{"id": "1.0"}]}));
    let delivering = |id: &str| SprintEdit {
        release: FieldChange::Set(ReleaseId::parse(id).unwrap()),
        ..kept()
    };
    assert_eq!(
        refused(&mut p, |p| add_sprint(
            p,
            Some(&named("A")),
            &delivering("2.0"),
            None
        )),
        "no release '2.0'; the releases: 1.0"
    );
    assert_eq!(
        refused(&mut p, |p| edit_sprint(p, &named("A"), &delivering("2.0"))),
        "no sprint 'A'; the sprints: none yet: atm sprint add"
    );
    let added = add_sprint(&mut p, Some(&named("A")), &delivering("1.0"), None).unwrap();
    assert_eq!(added.release().map(ReleaseId::as_str), Some("1.0"));
    assert_eq!(
        refused(&mut p, |p| edit_sprint(p, &named("A"), &delivering("2.0"))),
        "no release '2.0'; the releases: 1.0"
    );
}

#[test]
fn editing_a_sprint_changes_removes_or_leaves_each_field() {
    let mut p = project(
        json!([]),
        json!({"sprints": [{"id": "A", "goal": "g", "due": "2026-01-01"}]}),
    );
    let edit = SprintEdit {
        goal: FieldChange::Set("new".into()),
        due: FieldChange::Remove,
        ..kept()
    };
    let (sprint, changed) = edit_sprint(&mut p, &named("a"), &edit).unwrap();
    assert_eq!(changed, ["goal", "due"]);
    assert_eq!(
        json!(SprintDetails::of(sprint)),
        json!({"id": "A", "goal": "new", "state": "planned"}),
        "served with its state said"
    );
    assert_eq!(
        document(&p)["meta"]["sprints"][0],
        json!({"id": "A", "goal": "new"}),
        "stored as the file had it, but for what changed"
    );
    let (_, changed) = edit_sprint(&mut p, &named("A"), &edit).unwrap();
    assert!(changed.is_empty(), "the same values change nothing");
    let due = SprintEdit {
        due: FieldChange::Set(date("2026-02-01")),
        ..kept()
    };
    let (sprint, changed) = edit_sprint(&mut p, &named("A"), &due).unwrap();
    assert_eq!(
        (changed, sprint.due().map(Date::as_str)),
        (vec!["due".to_string()], Some("2026-02-01"))
    );
}

#[test]
fn an_unknown_sprint_is_refused_with_the_sprints_named() {
    let mut empty = project(json!([]), json!({}));
    assert_eq!(
        refused(&mut empty, |p| edit_sprint(p, &named("X"), &kept())),
        "no sprint 'X'; the sprints: none yet: atm sprint add"
    );
    let mut p = project(json!([]), json!({"sprints": [{"id": "A"}, {"id": "B"}]}));
    let x = named("X");
    for message in [
        refused(&mut p, |p| start_sprint(p, &x)),
        refused(&mut p, |p| close_sprint(p, &x, None, None, false)),
        refused(&mut p, |p| delete_sprint(p, &x, None, false)),
        refused(&mut p, |p| rename_sprint(p, &x, &named("Y"))),
    ] {
        assert_eq!(message, "no sprint 'X'; the sprints: A, B");
    }
    // A destination: one of the words, else a sprint the project has
    assert_eq!(
        sprint_destination(&p, "next", EVERY_WORD).unwrap(),
        SprintDestination::Next
    );
    assert_eq!(
        sprint_destination(&p, "B", EVERY_WORD).unwrap(),
        SprintDestination::Sprint(named("B"))
    );
    assert!(sprint_destination(&p, "a;b", EVERY_WORD).is_err());
}

#[test]
fn renaming_a_sprint_renames_it_everywhere_it_is_named() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "status": "todo", "sprint": "Old", "updated_at": "2020-01-01T00:00:00Z"},
            {"id": "T-2", "status": "todo", "sprint": "B", "sprint_history": [{"sprint": "old", "from": "x"}]},
            {"id": "T-3", "status": "todo"}
        ]),
        json!([{"id": "T-0", "status": "done", "sprint": "Old"}]),
        json!({"sprints": [
            {"id": "Prev", "state": "closed", "report": {"to": "Old"}},
            {"id": "Old"}, {"id": "B"}
        ]}),
    );
    let renamed = rename_sprint(&mut p, &named("old"), &named("Renamed")).unwrap();
    assert_eq!(
        renamed,
        SprintRename {
            from: named("Old"),
            to: named("Renamed"),
            tasks: 2,
            archived: 1,
            reports: 1
        }
    );
    let doc = document(&p);
    assert_eq!(doc["tasks"][0]["sprint"], json!("Renamed"));
    assert_eq!(
        doc["tasks"][0]["updated_at"],
        json!("2020-01-01T00:00:00Z"),
        "the task isn't touched"
    );
    assert_eq!(
        doc["tasks"][1]["sprint_history"][0]["sprint"],
        json!("Renamed")
    );
    assert_eq!(doc["meta"]["sprints"][0]["report"]["to"], json!("Renamed"));
    assert_eq!(
        p.store().list_archived().unwrap()[0]
            .sprint()
            .map(SprintId::as_str),
        Some("Renamed")
    );
}

#[test]
fn a_rename_needs_a_new_free_name_that_fits() {
    let mut p = project(
        json!([{"id": "T-1", "status": "todo", "sprint_history": [{"sprint": "Gone"}]}]),
        json!({"sprints": [{"id": "A"}, {"id": "B"}]}),
    );
    // A name no sprint may have is the edge's to refuse (a_sprint_name_given_is_trimmed_and_checked); a word atm takes
    // is refused here too
    for (new, message) in [
        ("A", "the sprint is already called 'A'"),
        (
            "b",
            "there is already a sprint 'B' (or tasks' history names one)",
        ),
        (
            "gone",
            "there is already a sprint 'Gone' (or tasks' history names one)",
        ),
        (
            "next",
            "'next' is a word atm takes for itself (backlog, new, active, next): name the sprint otherwise",
        ),
    ] {
        assert_eq!(
            refused(&mut p, |p| rename_sprint(p, &named("A"), &named(new))),
            message
        );
    }
    // its own name in another case is its own; what names have is fine
    assert_eq!(
        rename_sprint(&mut p, &named("A"), &named("a")).unwrap().to,
        "a"
    );
    for fine in [
        "Task&review state machine",
        "Code reviews: records and CLI",
        "The app, continued",
        "Nov 20-3:05pm",
        "Café (v2) / #3+",
    ] {
        assert_eq!(
            rename_sprint(&mut p, &named("B"), &sprint_name(fine).unwrap())
                .unwrap()
                .to,
            fine
        );
        rename_sprint(&mut p, &named(fine), &named("B")).unwrap();
    }
}

#[test]
fn only_a_planned_sprint_starts_and_one_at_a_time() {
    let mut p = project(
        json!([]),
        json!({"sprints": [{"id": "Done", "state": "closed"}, {"id": "Now", "state": "active"}, {"id": "Next"}]}),
    );
    assert_eq!(
        refused(&mut p, |p| start_sprint(p, &named("Done"))),
        "the sprint 'Done' is closed; closed sprints aren't started again"
    );
    assert_eq!(
        refused(&mut p, |p| start_sprint(p, &named("Now"))),
        "the sprint 'Now' is already active"
    );
    assert_eq!(
        refused(&mut p, |p| start_sprint(p, &named("Next"))),
        "the sprint 'Now' is active; close it first (one active sprint at a time)"
    );
    close_sprint(&mut p, &named("Now"), None, None, false).unwrap();
    let started = start_sprint(&mut p, &named("Next")).unwrap();
    // Started now, by the project's clock
    assert_eq!(started.started_at(), Some(p.now()));
}

/// A claim never refuses (ATM-1161): work in progress is carried, or moved, in progress
#[test]
fn a_sprint_with_work_in_progress_is_closed_or_deleted_its_work_carried() {
    let tasks = json!([
        {"id": "T-1", "status": "in_progress", "sprint": "S"},
        {"id": "T-2", "status": "in_progress", "sprint": "S"}
    ]);
    let meta = json!({"sprints": [{"id": "S", "state": "active"}, {"id": "N"}]});
    let mut p = project(tasks.clone(), meta.clone());
    let closed = close_sprint(&mut p, &named("S"), Some(&to("N")), None, false).unwrap();
    assert_eq!(closed.report.carried, ["T-1", "T-2"]);
    let doc = document(&p);
    assert_eq!(doc["tasks"][0]["sprint"], json!("N"));
    assert_eq!(doc["tasks"][0]["status"], json!("in_progress"));
    let mut p = project(tasks, meta);
    let deleted = delete_sprint(&mut p, &named("S"), None, false).unwrap();
    assert_eq!(deleted.moved.len(), 2);
    assert_eq!(document(&p)["tasks"][1]["status"], json!("in_progress"));
}

#[test]
fn batch_tasks_wait_for_the_end_of_sprint_review_before_the_close() {
    let mut p = project(
        json!([{"id": "T-1", "status": "done", "sprint": "S", "sprint_review": "pending"}]),
        json!({"sprints": [{"id": "S", "state": "active"}]}),
    );
    assert_eq!(
        refused(&mut p, |p| close_sprint(p, &named("S"), None, None, false)),
        "T-1 waits for the end-of-sprint review: review it with the user (/atm-close-sprint), then close with --reviewed"
    );
    close_sprint(&mut p, &named("S"), None, None, true).unwrap();
    let doc = document(&p);
    assert_eq!(doc["tasks"][0]["sprint_review"], json!("reviewed"));
    assert_eq!(doc["tasks"][0]["updated_by"], json!("alice"));
}

#[test]
fn a_closed_sprint_isnt_closed_again() {
    let mut p = project(
        json!([]),
        json!({"sprints": [{"id": "S", "state": "closed"}]}),
    );
    assert_eq!(
        refused(&mut p, |p| close_sprint(p, &named("S"), None, None, false)),
        "the sprint 'S' is already closed"
    );
}

#[test]
fn closing_carries_to_the_backlog_or_an_open_sprint_but_not_to_itself_or_a_closed_one() {
    let meta = json!({"sprints": [
        {"id": "S", "state": "active"}, {"id": "Next"}, {"id": "Old", "state": "closed"}
    ]});
    let tasks = json!([
        {"id": "T-1", "status": "todo", "sprint": "S"},
        {"id": "T-2", "status": "blocked", "sprint": "S"},
        {"id": "T-3", "status": "skipped", "sprint": "S"}
    ]);
    let mut p = project(tasks.clone(), meta.clone());
    let s = named("S");
    assert_eq!(
        refused(&mut p, |p| close_sprint(p, &s, None, None, false)),
        "T-1, T-2 aren't finished: say where they go with --carry-to <sprint>, new or backlog"
    );
    assert_eq!(
        refused(&mut p, |p| close_sprint(p, &s, Some(&to("s")), None, false)),
        "the tasks can't be carried to the sprint that is closing ('S')"
    );
    assert_eq!(
        refused(&mut p, |p| close_sprint(
            p,
            &s,
            Some(&to("Old")),
            None,
            false
        )),
        "the sprint 'Old' is closed; a task can only go into a planned or active sprint"
    );
    assert_eq!(
        refused(&mut p, |p| close_sprint(
            p,
            &s,
            Some(&to("Next")),
            Some(&named("N")),
            false
        )),
        "--name names a new sprint: use it with --carry-to new"
    );
    // `active` isn't a word --carry-to takes: a sprint's name there, and no open sprint has it
    assert_eq!(
        refused(&mut p, |p| close_sprint(
            p,
            &s,
            Some(&SprintDestination::parse("active", CARRY_TO_WORDS).unwrap()),
            None,
            false
        )),
        "no sprint 'active'; the open sprints: S, Next"
    );
    // `next` names the sprint Next there
    let next = SprintDestination::parse("next", CARRY_TO_WORDS).unwrap();
    let closed = close_sprint(&mut p, &s, Some(&next), None, false).unwrap();
    assert_eq!(closed.target, Some(named("Next")));
    assert_eq!(
        closed.report,
        SprintReport::new(
            Vec::new(),
            vec!["T-1".into(), "T-2".into()],
            Vec::new(),
            Some("Next".into())
        )
    );
    assert_eq!(
        json!(closed.sprint)["report"],
        json!({"done": [], "carried": ["T-1", "T-2"], "added": [], "to": "Next"}),
        "stored on the sprint"
    );
    let doc = document(&p);
    assert_eq!(
        (
            doc["tasks"][0]["sprint"].clone(),
            doc["tasks"][1]["status"].clone()
        ),
        (json!("Next"), json!("blocked")),
        "carried tasks keep their status"
    );
    assert_eq!(doc["tasks"][2]["sprint"], json!("S"), "finished work stays");
    let mut p = project(tasks, meta);
    let closed = close_sprint(&mut p, &s, Some(&to("backlog")), None, false).unwrap();
    assert_eq!(closed.target, None);
    assert_eq!(closed.sprint.carried_to(), Some("backlog"));
    assert!(document(&p)["tasks"][0].get("sprint").is_none());
}

#[test]
fn a_finished_sprints_report_counts_the_archive_and_the_tasks_added_mid_sprint() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "status": "done", "sprint": "S",
             "sprint_history": [{"sprint": "S", "from": "2026-01-02T00:00:00Z"}]},
            {"id": "T-2", "status": "done", "sprint": "S",
             "sprint_history": [{"sprint": "S", "from": "2025-12-31T00:00:00Z"}]}
        ]),
        json!([{"id": "T-0", "status": "done", "sprint": "S"}]),
        json!({"sprints": [{"id": "S", "state": "active", "start": "2026-01-01T00:00:00Z"}]}),
    );
    let closed = close_sprint(&mut p, &named("S"), Some(&to("backlog")), None, false).unwrap();
    // nothing carried: no "to"
    assert_eq!(
        closed.report,
        SprintReport::new(
            vec!["T-1".into(), "T-2".into(), "T-0".into()],
            Vec::new(),
            vec!["T-1".into()],
            None
        )
    );
    assert_eq!(
        json!(closed.sprint)["report"],
        json!({"done": ["T-1", "T-2", "T-0"], "carried": [], "added": ["T-1"]})
    );
    assert_eq!(closed.sprint.state(), SprintState::Closed);
    assert!(closed.sprint.ended_at().is_some());
    assert!(closed.was_active);
}

#[test]
fn a_closed_sprint_with_tasks_stays_and_an_open_one_needs_force() {
    let mut p = project_with_archive(
        json!([{"id": "T-2", "status": "todo", "sprint": "B", "sprint_history": [{"sprint": "A"}]}]),
        json!([{"id": "T-1", "status": "done", "sprint": "C"}]),
        json!({"sprints": [{"id": "A"}, {"id": "B"}, {"id": "C", "state": "closed"}, {"id": "E", "state": "closed"}]}),
    );
    assert_eq!(
        refused(&mut p, |p| delete_sprint(p, &named("C"), None, true)),
        "the sprint 'C' is closed and had tasks (T-1): its record and report stay; only an empty sprint can be deleted"
    );
    assert_eq!(
        refused(&mut p, |p| delete_sprint(p, &named("A"), None, false)),
        "tasks finished in the sprint 'A' or moved on from it (T-2): delete it with --force to drop that record (its tasks go to --move-to, the backlog by default)"
    );
    let gone = delete_sprint(&mut p, &named("E"), None, false).unwrap();
    assert_eq!(
        gone.state,
        SprintState::Closed,
        "an empty closed sprint goes"
    );
    delete_sprint(&mut p, &named("A"), None, true).unwrap();
    assert_eq!(sprint_ids(&p), ["B", "C"]);
}

#[test]
fn a_deleted_sprints_unfinished_tasks_move_where_asked() {
    let meta = json!({"sprints": [{"id": "S"}, {"id": "T"}, {"id": "Old", "state": "closed"}]});
    let tasks = json!([
        {"id": "T-1", "status": "todo", "sprint": "S"},
        {"id": "T-2", "status": "in_review", "sprint": "S"},
        {"id": "T-3", "status": "todo", "sprint": "T"}
    ]);
    let mut p = project(tasks.clone(), meta.clone());
    let s = named("S");
    assert_eq!(
        refused(&mut p, |p| delete_sprint(p, &s, Some(&to("S")), false)),
        "the tasks can't move to the sprint being deleted ('S')"
    );
    assert_eq!(
        refused(&mut p, |p| delete_sprint(p, &s, Some(&to("Old")), false)),
        "the sprint 'Old' is closed; a task can only go into a planned or active sprint"
    );
    // `new`, `active` and `next` aren't words --move-to takes: sprints' names there, and no open sprint has one
    for word in ["new", "active", "next"] {
        let to = SprintDestination::parse(word, MOVE_TO_WORDS).unwrap();
        assert_eq!(
            refused(&mut p, |p| delete_sprint(p, &s, Some(&to), false)),
            format!("no sprint '{word}'; the open sprints: S, T")
        );
    }
    let deleted = delete_sprint(&mut p, &s, Some(&to("t")), false).unwrap();
    assert_eq!(
        (deleted.moved.clone(), deleted.target.clone()),
        (vec![Some(tid("T-1")), Some(tid("T-2"))], Some(named("T")))
    );
    let doc = document(&p);
    assert_eq!(doc["tasks"][0]["sprint"], json!("T"));
    assert_eq!(doc["tasks"][0]["updated_by"], json!("alice"));
    let mut p = project(tasks, meta);
    let deleted = delete_sprint(&mut p, &s, None, false).unwrap();
    assert_eq!(deleted.target, None);
    assert!(document(&p)["tasks"][1].get("sprint").is_none());
}

#[test]
fn moving_is_all_or_nothing_and_names_what_it_cant_move() {
    let mut p = project_with_archive(
        json!([
            {"id": "T-1", "status": "todo"},
            {"id": "T-2", "status": "done"},
            {"id": "T-3", "status": "blocked"},
            {"id": "T-4", "status": "in_review"}
        ]),
        json!([{"id": "T-0", "status": "done"}]),
        json!({"sprints": [{"id": "A"}]}),
    );
    for (ids, message) in [
        (vec!["T-1", "T-9"], "no task T-9"),
        (
            vec!["T-1", "T-0"],
            "no task T-0 (it is archived: atm db unarchive brings it back)",
        ),
        (
            vec!["T-1", "T-2"],
            "T-2 is done: finished work stays in the sprint it was done in",
        ),
    ] {
        let ids = tids(&ids);
        assert_eq!(refused(&mut p, |p| move_tasks(p, &ids, &to("A"))), message);
    }
    assert_eq!(
        refused(&mut p, |p| move_tasks(p, &tids(&["T-1"]), &to("active"))),
        "no sprint is active (atm sprint start <name>)"
    );
    // `new` isn't a word --to takes: a sprint's name there, and no open sprint has it
    assert_eq!(
        refused(&mut p, |p| move_tasks(
            p,
            &tids(&["T-1"]),
            &SprintDestination::parse("new", MOVE_WORDS).unwrap()
        )),
        "no sprint 'new'; the open sprints: A"
    );
    let moved = move_tasks(&mut p, &tids(&["T-3", "T-4"]), &to("A")).unwrap();
    assert_eq!(moved.len(), 2, "blocked and in-review tasks move");
}

#[test]
fn a_destination_is_one_of_the_words_else_a_sprints_name_and_is_shown_as_given() {
    for (text, destination) in [
        ("backlog", SprintDestination::Backlog),
        ("new", SprintDestination::New),
        ("active", SprintDestination::Active),
        ("next", SprintDestination::Next),
        ("Next", SprintDestination::Sprint(named("Next"))),
        ("S1", SprintDestination::Sprint(named("S1"))),
    ] {
        assert_eq!(to(text), destination, "{text}");
        assert_eq!(destination.to_string(), text);
    }
    for not_a_name in ["", "a;b"] {
        assert!(
            SprintDestination::parse(not_a_name, EVERY_WORD).is_err(),
            "{not_a_name:?}"
        );
    }
}

#[test]
fn a_word_an_option_doesnt_take_names_a_sprint_there() {
    for (words, text, destination) in [
        (CARRY_TO_WORDS, "new", SprintDestination::New),
        (
            CARRY_TO_WORDS,
            "active",
            SprintDestination::Sprint(named("active")),
        ),
        (
            CARRY_TO_WORDS,
            "next",
            SprintDestination::Sprint(named("next")),
        ),
        (MOVE_TO_WORDS, "backlog", SprintDestination::Backlog),
        (
            MOVE_TO_WORDS,
            "new",
            SprintDestination::Sprint(named("new")),
        ),
        (MOVE_WORDS, "next", SprintDestination::Next),
        (MOVE_WORDS, "new", SprintDestination::Sprint(named("new"))),
    ] {
        assert_eq!(
            SprintDestination::parse(text, words).unwrap(),
            destination,
            "{text}"
        );
    }
}

#[test]
fn the_library_refuses_a_word_an_option_doesnt_take() {
    let mut p = project(
        json!([{"id": "T-1", "status": "todo", "sprint": "A"}]),
        json!({"sprints": [{"id": "A", "state": "active"}, {"id": "B"}]}),
    );
    assert_eq!(
        close_sprint(
            &mut p,
            &named("A"),
            Some(&SprintDestination::Next),
            None,
            false
        )
        .unwrap_err()
        .to_string(),
        "--carry-to doesn't take next"
    );
    assert_eq!(
        delete_sprint(&mut p, &named("B"), Some(&SprintDestination::Active), true)
            .unwrap_err()
            .to_string(),
        "--move-to doesn't take active"
    );
    assert_eq!(
        move_tasks(&mut p, &[tid("T-1")], &SprintDestination::New)
            .unwrap_err()
            .to_string(),
        "--to doesn't take new"
    );
}

#[test]
fn a_move_to_where_the_task_is_changes_nothing_on_it() {
    let mut p = project(
        json!([{"id": "T-1", "status": "todo", "sprint": "A", "updated_at": "2020-01-01T00:00:00Z"}]),
        json!({"sprints": [{"id": "A"}]}),
    );
    let moved = move_tasks(&mut p, &tids(&["T-1"]), &to("A")).unwrap();
    assert_eq!(
        serde_json::to_value(&moved).unwrap(),
        json!([{"id": "T-1", "from": "A", "to": "A"}])
    );
    assert_eq!(
        document(&p)["tasks"][0]["updated_at"],
        json!("2020-01-01T00:00:00Z")
    );
}

#[test]
fn next_is_the_first_planned_sprint_after_the_tasks_own() {
    let mut p = project(
        json!([
            {"id": "T-1", "status": "todo"},
            {"id": "T-2", "status": "todo", "sprint": "Old"},
            {"id": "T-3", "status": "todo", "sprint": "Now"},
            {"id": "T-4", "status": "todo", "sprint": "P1"}
        ]),
        json!({"sprints": [
            {"id": "Old", "state": "closed"}, {"id": "Now", "state": "active"},
            {"id": "P1"}, {"id": "P2"}
        ]}),
    );
    let ids = tids(&["T-1", "T-2", "T-3", "T-4"]);
    let moved = move_tasks(&mut p, &ids, &to("next")).unwrap();
    let went: Vec<Option<&str>> = moved
        .iter()
        .map(|m| m.to.as_ref().map(SprintId::as_str))
        .collect();
    // from the backlog, a closed sprint or the active one: the first planned after it; from P1: P2
    assert_eq!(went, [Some("P1"), Some("P1"), Some("P1"), Some("P2")]);
    let mut none = project(json!([{"id": "T-1", "status": "todo"}]), json!({}));
    assert_eq!(
        refused(&mut none, |p| move_tasks(p, &tids(&["T-1"]), &to("next"))),
        "T-1: no planned sprint after the active one; add one with atm sprint add [\"<name>\"]"
    );
}

#[test]
fn the_sprint_list_counts_tasks_by_kind_with_the_archive_and_hides_closed_sprints_unless_asked() {
    let p = project_with_archive(
        json!([
            {"id": "T-1", "status": "todo", "sprint": "A"},
            {"id": "T-2", "status": "done", "sprint": "a", "sprint_review": "pending"},
            {"id": "T-3", "status": "todo"},
            {"id": "T-4", "status": "done"},
            {"id": "T-5", "status": "todo", "sprint": "C"}
        ]),
        json!([
            {"id": "T-0", "status": "done", "sprint": "A"},
            {"id": "T-9", "status": "todo"}
        ]),
        json!({"sprints": [{"id": "A", "state": "active"}, {"id": "C", "state": "closed"}]}),
    );
    let listed = list_sprints(&p, false).unwrap();
    assert_eq!(listed.sprints.len(), 1);
    let a = &listed.sprints[0];
    assert_eq!((a.tasks, a.review_pending), (3, 1));
    assert_eq!(
        a.by_kind,
        [Kind::Todo, Kind::Done, Kind::Done].into_iter().collect()
    );
    // Served as the sprint with its counts beside its fields
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        json!({"id": "A", "state": "active", "tasks": 3, "by_kind": {"todo": 1, "done": 2}, "review_pending": 1})
    );
    // the backlog: unfinished tasks in tasks.json in no sprint
    assert_eq!(listed.backlog, 1);
    assert!(listed.has_sprints);
    assert_eq!(list_sprints(&p, true).unwrap().sprints.len(), 2);
    let plain = project(json!([]), json!({}));
    let listed = list_sprints(&plain, true).unwrap();
    assert!(!listed.has_sprints && listed.sprints.is_empty());
}

/// A store that keeps its sprints' counts (the sidedb store's aggregates, ATM-1081) gives them; a sprint it keeps none
/// for has none
#[test]
fn the_sprint_list_takes_the_counts_a_store_keeps() {
    let kept: std::collections::BTreeMap<SprintId, KindCounts> = [(
        SprintId::parse("A").unwrap(),
        [Kind::Done, Kind::Done, Kind::Active].into_iter().collect(),
    )]
    .into_iter()
    .collect();
    let store = MemoryStore::new(
        list(json!([{"id": "T-1", "status": "todo", "sprint": "A"}])),
        Vec::new(),
        &serde_json::from_value(json!({"sprints": [{"id": "A"}, {"id": "B"}]})).unwrap(),
    )
    .unwrap()
    .with_sprint_counts(kept);
    let listed = list_sprints(&MemoryRuntime::of(store).open("p1"), false).unwrap();
    let counts: Vec<(usize, usize)> = listed
        .sprints
        .iter()
        .map(|s| (s.tasks, s.by_kind.of(Kind::Done)))
        .collect();
    assert_eq!(counts, [(3, 2), (0, 0)]);
}

#[test]
fn the_backlog_lists_its_finished_tasks_only_when_asked() {
    let p = project(
        json!([
            {"id": "T-1", "status": "todo"},
            {"id": "T-2", "status": "done"},
            {"id": "T-3", "status": "skipped"},
            {"id": "T-4", "status": "todo", "sprint": "A"}
        ]),
        json!({"sprints": [{"id": "A"}]}),
    );
    let ids = |finished: bool| -> Vec<Value> {
        backlog_tasks(&p, finished)
            .unwrap()
            .0
            .iter()
            .map(|t| json!(t.id()))
            .collect()
    };
    assert_eq!(ids(false), [json!("T-1")]);
    assert_eq!(ids(true), [json!("T-1"), json!("T-2"), json!("T-3")]);
}

#[test]
fn a_sprint_is_added_started_and_listed_with_its_counts() {
    let mut p = project(json!([{"id": "T-1", "status": "todo"}]), json!({}));
    let edit = SprintEdit {
        goal: FieldChange::Set("goal".into()),
        due: FieldChange::Set(date("2026-06-01")),
        ..kept()
    };
    let added = add_sprint(&mut p, Some(&named("One")), &edit, None).unwrap();
    assert_eq!(
        json!(added),
        json!({"id": "One", "state": "planned", "goal": "goal", "due": "2026-06-01"})
    );
    assert!(add_sprint(&mut p, Some(&named("one")), &kept(), None).is_err());
    move_tasks(&mut p, &tids(&["T-1"]), &to("One")).unwrap();
    let started = start_sprint(&mut p, &named("one")).unwrap();
    assert_eq!(started.state(), SprintState::Active);
    assert!(start_sprint(&mut p, &named("One")).is_err());
    let listed = list_sprints(&p, false).unwrap();
    assert_eq!(listed.sprints[0].tasks, 1);
    assert_eq!(listed.sprints[0].by_kind.of(Kind::Todo), 1);
    assert_eq!(listed.backlog, 0);
}

#[test]
fn closing_carries_the_unfinished_tasks_and_records_the_report() {
    let mut p = project(
        json!([
            {"id": "T-1", "status": "done", "sprint": "S"},
            {"id": "T-2", "status": "todo", "sprint": "S"}
        ]),
        json!({"sprints": [{"id": "S", "state": "active"}]}),
    );
    let err = close_sprint(&mut p, &named("S"), None, None, false).unwrap_err();
    assert!(err.to_string().starts_with("T-2 isn't finished"), "{err}");
    let closed = close_sprint(
        &mut p,
        &named("S"),
        Some(&to("new")),
        Some(&named("Later")),
        false,
    )
    .unwrap();
    assert_eq!(
        json!(closed.sprint)["report"],
        json!({"done": ["T-1"], "carried": ["T-2"], "added": [], "to": "Later"})
    );
    assert_eq!(closed.report.to.as_deref(), Some("Later"));
    assert!(closed.was_active);
    assert_eq!(
        closed.created.as_ref().map(|s| s.id().as_str()),
        Some("Later")
    );
    let doc = serde_json::to_value(p.store().record().unwrap()).unwrap();
    assert_eq!(doc["tasks"][1]["sprint"], json!("Later"));
    assert_eq!(doc["meta"]["sprints"][1]["id"], json!("Later"));
}

#[test]
fn a_sprint_with_a_history_is_deleted_only_with_force() {
    let mut p = project(
        json!([{"id": "T-1", "status": "done", "sprint": "S"}]),
        json!({"sprints": [{"id": "S"}, {"id": "Empty"}]}),
    );
    assert!(delete_sprint(&mut p, &named("S"), None, false).is_err());
    let gone = delete_sprint(&mut p, &named("Empty"), None, false).unwrap();
    assert_eq!(gone.moved.len(), 0);
    let forced = delete_sprint(&mut p, &named("S"), None, true).unwrap();
    assert_eq!(forced.moved, [Some(tid("T-1"))]);
    assert_eq!(
        serde_json::to_value(p.store().record().unwrap()).unwrap()["meta"]["sprints"],
        json!([])
    );
}

#[test]
fn moving_takes_tasks_in_progress_and_knows_next_and_active() {
    let mut p = project(
        json!([
            {"id": "T-1", "status": "todo"},
            {"id": "T-2", "status": "in_progress"}
        ]),
        json!({"sprints": [{"id": "A", "state": "active"}, {"id": "B"}]}),
    );
    // In progress, it moves (ATM-1161), and back to the backlog
    assert_eq!(
        move_tasks(&mut p, &tids(&["T-2"]), &to("A")).unwrap()[0].to,
        Some(named("A"))
    );
    move_tasks(&mut p, &tids(&["T-2"]), &to("backlog")).unwrap();
    let moved = move_tasks(&mut p, &tids(&["T-1"]), &to("next")).unwrap();
    assert_eq!(
        moved,
        [TaskMove {
            id: Some(tid("T-1")),
            from: None,
            to: Some(named("B"))
        }]
    );
    let err = move_tasks(&mut p, &tids(&["T-1"]), &to("next")).unwrap_err();
    assert!(
        err.to_string()
            .starts_with("T-1: no planned sprint after B"),
        "{err}"
    );
    let moved = move_tasks(&mut p, &tids(&["T-1"]), &to("active")).unwrap();
    assert_eq!(moved[0].to, Some(named("A")));
    // T-2, in progress in no sprint, is the backlog's
    let (backlog, _) = backlog_tasks(&p, false).unwrap();
    assert_eq!(backlog[0].id(), Some(&tid("T-2")));
    let moved = move_tasks(&mut p, &tids(&["T-1"]), &to("backlog")).unwrap();
    assert_eq!(
        (moved[0].from.clone(), moved[0].to.clone()),
        (Some(named("A")), None)
    );
}
