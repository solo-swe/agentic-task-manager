use atm_db::MemoryStore;
use serde_json::{Value, json};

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

fn held(history: &ProjectHistory) -> Vec<(String, bool)> {
    let mut ids: Vec<(String, bool)> = history
        .tasks()
        .map(|f| (f.id().unwrap().to_string(), f.archived))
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
               "description": "long", "completed_at": "2026-12-20T10:00:00Z"}),
        json!({"id": "T-2", "number": 2, "status": "skipped"}),
        json!({"id": "T-3", "number": 3, "status": "todo"}),
    ]
}

#[test]
fn it_keeps_the_finished_working_tasks_and_the_archive_with_their_shown_fields_only() {
    let p = project(tasks(), vec![json!({"id": "A-1", "status": "done"})]);
    let history = ProjectHistory::read(&p).unwrap();
    assert_eq!(
        held(&history),
        [
            ("A-1".into(), true),
            ("T-1".into(), false),
            ("T-2".into(), false)
        ]
    );
    let first = history
        .tasks()
        .find(|f| f.id() == Some(&tid("T-1")))
        .unwrap();
    assert_eq!(first.kind, Some(Kind::Done));
    assert_eq!(
        first.key.as_ref().map(ToString::to_string),
        Some("ATM-1".into())
    );
    assert_eq!(first.task.description(), None, "the description isn't kept");
    assert_eq!(
        first.task.name().unwrap().chars().count(),
        super::super::NAME_CAP
    );
    assert!(first.task.completed_at().is_some());
    assert!(first.last_activity.is_some());
}

#[test]
fn each_change_told_keeps_drops_or_asks_for_a_read() {
    let p = project(tasks(), Vec::new());
    let mut history = ProjectHistory::read(&p).unwrap();
    let data = p.data();
    let vocab = &data.vocabulary().unwrap();
    let record = &data.settings().unwrap();
    let shown = FactsContext {
        vocab,
        record,
        now: p.now(),
    };
    let told = history.told(
        vec![
            Change::Kept(task(json!({"id": "T-3", "status": "done"}))),
            Change::Kept(task(json!({"id": "T-1", "status": "todo"}))),
            Change::Removed(tid("T-2")),
            Change::Kept(task(json!({"status": "done"}))),
        ],
        &shown,
    );
    assert_eq!(told, Telling::Applied);
    assert_eq!(held(&history), [("T-3".into(), false)]);
    assert_eq!(
        history.told(vec![Change::Reset], &shown),
        Telling::ReadAgain
    );
}

#[test]
fn caught_up_it_holds_what_was_written_since_it_was_read() {
    let p = project(tasks(), Vec::new());
    let history = ProjectHistory::read(&p).unwrap();
    let mut dao = p.data().view().task_dao().unwrap();
    dao.update(&task(json!({"id": "T-3", "number": 3, "status": "done"})))
        .unwrap();
    drop(dao);
    let history = history.caught_up(&p).unwrap();
    assert_eq!(
        held(&history),
        [
            ("T-1".into(), false),
            ("T-2".into(), false),
            ("T-3".into(), false)
        ]
    );
    let unchanged = history.caught_up(&p).unwrap();
    assert_eq!(held(&unchanged).len(), 3);
}
