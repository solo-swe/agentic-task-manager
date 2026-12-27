use atm_db::MemoryStore;
use serde_json::{Value, json};
use std::sync::Arc;

use super::*;
use crate::runtime::MemoryRuntime;

fn task(value: Value) -> Task {
    serde_json::from_value(value).expect("a task")
}

fn project(tasks: Vec<Value>, archive: Vec<Value>) -> Project {
    let store = MemoryStore::new(
        tasks.into_iter().map(task).collect(),
        archive.into_iter().map(task).collect(),
        json!({"key": "ATM", "format": 2}).as_object().unwrap(),
    )
    .unwrap();
    MemoryRuntime::of(store).open("p1")
}

fn held(index: &TaskDigest) -> Vec<(String, bool)> {
    let mut ids: Vec<(String, bool)> = index
        .tasks()
        .map(|t| (t.id().unwrap().to_string(), t.archived))
        .collect();
    ids.sort();
    ids
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn tasks() -> Vec<Value> {
    vec![
        json!({"id": "T-1", "number": 1, "status": "done", "name": "x".repeat(100),
               "description": "long", "labels": ["ux"], "completed_at": "2026-12-20T10:00:00Z"}),
        json!({"id": "T-2", "number": 2, "status": "skipped"}),
        json!({"id": "T-3", "number": 3, "status": "todo"}),
    ]
}

#[test]
fn it_keeps_every_working_task_and_the_archive_with_the_fields_it_counts_only() {
    let p = project(tasks(), vec![json!({"id": "A-1", "status": "done"})]);
    let index = TaskDigest::read(&p).unwrap();
    assert_eq!(
        held(&index),
        [
            ("A-1".into(), true),
            ("T-1".into(), false),
            ("T-2".into(), false),
            ("T-3".into(), false)
        ]
    );
    let first = index.tasks().find(|t| t.id() == Some(&tid("T-1"))).unwrap();
    assert_eq!(first.kind, Some(Kind::Done));
    assert!(first.finished());
    assert_eq!(
        first.key.as_ref().map(ToString::to_string),
        Some("ATM-1".into())
    );
    assert_eq!(first.task.description(), None, "the description isn't kept");
    assert_eq!(first.task.labels().count(), 1, "the labels are");
    assert_eq!(
        first.task.name().unwrap().chars().count(),
        100,
        "its name whole"
    );
    assert_eq!(first.resolution, Some(atm_common::TaskResolution::Done));
    assert!(first.last_activity.is_some());
}

#[test]
fn each_change_told_is_kept_or_dropped_and_a_reset_asks_for_a_read() {
    let p = project(tasks(), Vec::new());
    let mut index = TaskDigest::read(&p).unwrap();
    let data = p.data();
    let vocab = &data.vocabulary().unwrap();
    let settings = &data.settings(&p.settings().unwrap());
    let shown = DigestContext {
        vocab,
        settings,
        now: p.now(),
    };
    let told = index.told(
        vec![
            Change::Kept(task(json!({"id": "T-3", "status": "done"}))),
            Change::Kept(task(json!({"id": "T-4", "status": "todo"}))),
            Change::Removed(tid("T-2")),
            Change::Kept(task(json!({"status": "done"}))),
        ],
        &shown,
    );
    assert_eq!(told, Telling::Applied);
    assert_eq!(
        held(&index),
        [
            ("T-1".into(), false),
            ("T-3".into(), false),
            ("T-4".into(), false)
        ]
    );
    let third = index.tasks().find(|t| t.id() == Some(&tid("T-3"))).unwrap();
    assert_eq!(third.kind, Some(Kind::Done), "as it is now");
    assert_eq!(index.told(vec![Change::Reset], &shown), Telling::ReadAgain);
}

#[test]
fn caught_up_it_holds_what_was_written_since_it_was_read() {
    let p = project(tasks(), Vec::new());
    let read = std::sync::Arc::new(TaskDigest::read(&p).unwrap());
    let mut dao = p.data().view().task_dao().unwrap();
    dao.delete(&tid("T-2")).unwrap();
    drop(dao);
    let index = TaskDigest::caught_up(std::sync::Arc::clone(&read), &p).unwrap();
    assert_eq!(held(&index), [("T-1".into(), false), ("T-3".into(), false)]);
    assert_eq!(
        held(&read).len(),
        3,
        "a reader still holding it keeps what it read"
    );
    let unchanged = TaskDigest::caught_up(std::sync::Arc::clone(&index), &p).unwrap();
    assert!(
        std::sync::Arc::ptr_eq(&index, &unchanged),
        "nothing changed: the same digest"
    );
}

type DigestFacts = Vec<(String, bool, Option<Kind>, Option<String>)>;

fn facts(index: &TaskDigest) -> DigestFacts {
    let mut facts: DigestFacts = index
        .tasks()
        .map(|t| {
            (
                t.id().unwrap().to_string(),
                t.archived,
                t.kind,
                t.sprint.as_ref().map(ToString::to_string),
            )
        })
        .collect();
    facts.sort_by(|a, b| a.0.cmp(&b.0));
    facts
}

fn caught_up_after(p: &mut Project, write: impl FnOnce(&mut Project)) -> Arc<TaskDigest> {
    let read = Arc::new(TaskDigest::read(p).unwrap());
    write(p);
    let caught = TaskDigest::caught_up(read, p).unwrap();
    assert_eq!(
        facts(&caught),
        facts(&TaskDigest::read(p).unwrap()),
        "the same as read now"
    );
    caught
}

#[test]
fn caught_up_after_an_archive_it_holds_the_moved_tasks_as_archived() {
    let mut tasks = tasks();
    tasks[0]["completed_at"] = json!("2020-01-01T00:00:00Z");
    let mut p = project(tasks, Vec::new());
    let request = crate::archive::ArchiveRequest {
        before: Some("2021-01-01".into()),
        ..crate::archive::ArchiveRequest::default()
    };
    let caught = caught_up_after(&mut p, |p| {
        let report = crate::archive::archive_finished(p, &request).unwrap();
        assert_eq!(report.moved, [Some(tid("T-1"))]);
    });
    assert!(
        caught
            .tasks()
            .any(|t| t.id() == Some(&tid("T-1")) && t.archived)
    );
}

#[test]
fn caught_up_after_a_sprint_is_added_its_tasks_are_read_again_in_it() {
    let mut tasks = tasks();
    tasks.push(json!({"id": "T-4", "number": 4, "status": "todo", "sprint": "B"}));
    let mut p = project(tasks, Vec::new());
    let caught = caught_up_after(&mut p, |p| {
        crate::sprints::add_sprint(
            p,
            Some(&atm_common::SprintId::parse("B").unwrap()),
            &crate::sprints::SprintEdit::default(),
            None,
        )
        .unwrap();
    });
    let fourth = caught
        .tasks()
        .find(|t| t.id() == Some(&tid("T-4")))
        .unwrap();
    assert_eq!(
        fourth.sprint.as_ref().map(ToString::to_string),
        Some("B".into())
    );
}

#[test]
fn a_search_kept_answers_as_the_store_does_until_the_store_is_written_to() {
    let tasks = [
        json!({"id": "T-1", "number": 1, "status": "todo", "name": "ledger pages"}),
        json!({"id": "T-2", "number": 2, "status": "todo", "name": "other"}),
        json!({"id": "IN-1", "number": 1, "status": "created", "collection": "inbox",
               "name": "ledger idea"}),
    ];
    let store = MemoryStore::new(
        tasks.into_iter().map(task).collect(),
        Vec::new(),
        json!({"key": "ATM", "format": 2}).as_object().unwrap(),
    )
    .unwrap();
    let runtime = MemoryRuntime::of(store);
    let p = runtime.open("p1");
    let kept = TaskDigests::default();
    let text = atm_common::search::SearchText::parse("ledger").unwrap();
    let found = |project: &Project| kept.found("one", &project.data(), &text).unwrap();
    assert_eq!(found(&p), p.data().search(&text).unwrap());
    assert_eq!(found(&p), [tid("T-1")], "the collection's own");
    assert_eq!(found(&p), [tid("T-1")], "asked again, the same");
    let mut dao = p.data().view().task_dao().unwrap();
    dao.create(&task(
        json!({"id": "T-3", "number": 3, "status": "todo", "name": "ledger more"}),
    ))
    .unwrap();
    drop(dao);
    let mut after = found(&runtime.open("p1"));
    after.sort();
    assert_eq!(
        after,
        [tid("T-1"), tid("T-3")],
        "written since: asked of the store again"
    );
    let inbox = p.on_collection(Collection::Inbox).unwrap();
    assert_eq!(found(&inbox), [tid("IN-1")], "the inbox's own, kept apart");
    let reopened = runtime.open("p1");
    for n in 0..70 {
        let other = atm_common::search::SearchText::parse(&format!("word{n}")).unwrap();
        assert_eq!(
            kept.found("one", &reopened.data(), &other).unwrap(),
            Vec::<TaskId>::new()
        );
    }
    assert_eq!(
        found(&reopened).len(),
        2,
        "past the searches kept, asked again"
    );
}

#[test]
fn a_phase_plan_is_worked_out_once_per_project_and_store_version() {
    let runtime = MemoryRuntime::of(
        MemoryStore::new(
            vec![task(json!({"id": "T-1", "number": 1, "status": "todo"}))],
            Vec::new(),
            json!({"key": "ATM", "format": 2}).as_object().unwrap(),
        )
        .unwrap(),
    );
    let p = runtime.open("p1");
    let kept = TaskDigests::default();
    let worked = std::cell::Cell::new(0);
    let plan_of = |project: &Project, key: &str| {
        kept.phase_plan(key, &project.data(), || {
            worked.set(worked.get() + 1);
            PhasePlan {
                vocabulary: project.data().vocabulary().unwrap(),
                record: ProjectRecord::default(),
                archived: Vec::new(),
            }
        })
        .unwrap()
    };
    let first = plan_of(&p, "one");
    assert!(Arc::ptr_eq(&first, &plan_of(&p, "one")), "kept");
    assert_eq!(worked.get(), 1);
    plan_of(&p, "two");
    assert_eq!(worked.get(), 2, "another project's own");
    let mut dao = p.data().view().task_dao().unwrap();
    dao.create(&task(json!({"id": "T-2", "number": 2, "status": "todo"})))
        .unwrap();
    drop(dao);
    assert!(!Arc::ptr_eq(&first, &plan_of(&runtime.open("p1"), "one")));
    assert_eq!(worked.get(), 3, "written since: worked out again");
}

#[test]
fn a_kept_digest_is_read_once_then_caught_up_one_per_project_and_collection() {
    let p = project(tasks(), Vec::new());
    let kept = TaskDigests::default();
    let count = |key: &str, project: &Project| {
        kept.with(key, project, |index| Ok(index.tasks().count()))
            .unwrap()
    };
    assert_eq!(count("one", &p), 3);
    let mut dao = p.data().view().task_dao().unwrap();
    dao.delete(&tid("T-3")).unwrap();
    drop(dao);
    assert_eq!(count("one", &p), 2, "caught up with the deletion");
    assert_eq!(
        kept.with("one", &p, |_| Err::<(), _>(atm_common::Error::failed(
            "asked"
        )))
        .unwrap_err(),
        atm_common::Error::failed("asked"),
        "what it is asked fails as it fails"
    );
    assert_eq!(count("one", &p), 2, "and the index is kept");
    let inbox = p.on_collection(Collection::Inbox).unwrap();
    assert_eq!(count("one", &inbox), 0, "the inbox's own index");
}
