use atm_common::{ComponentId, Label, ReleaseId, SprintId, TaskId, TypeId};
use atm_db::{ArchiveSupport, MemoryStore};
use serde_json::{Map, Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn tasks_of(tasks: &Value) -> Vec<atm_common::Task> {
    serde_json::from_value(tasks.clone()).unwrap()
}

fn by_name(tasks: &Value, meta: &Value) -> Project {
    let meta: Map<String, Value> = serde_json::from_value(meta.clone()).unwrap();
    MemoryRuntime::of(
        MemoryStore::new(tasks_of(tasks), Vec::new(), &meta)
            .unwrap()
            .with_archive_support(ArchiveSupport::NotNeeded("kept as items")),
    )
    .open("p1")
    .with_actor(Some("Ana".into()))
}

fn field(p: &Project, id: &str, key: &str) -> Value {
    let task = p
        .data()
        .task(&TaskId::parse(id).unwrap())
        .unwrap()
        .unwrap()
        .clone();
    json!(task)[key].clone()
}

fn project() -> Project {
    by_name(
        &json!([
            {"id": "T-1", "name": "a", "status": "todo", "type": "feature", "labels": ["ui"],
             "components": ["web"], "release": "r1"},
            {"id": "T-2", "name": "b", "status": "todo", "type": "bugfix", "labels": ["api"]},
            {"id": "T-3", "name": "c", "status": "todo", "type": "feature", "labels": ["ui", "api"]}
        ]),
        &json!({
            "releases": [{"id": "r1", "state": "planned"}],
            "sprints": [{"id": "S1", "state": "planned", "release": "r1"}],
            "components": [{"id": "web", "paths": ["web/**"]}]
        }),
    )
}

#[test]
fn a_label_rename_reaches_every_task_holding_it_and_no_other() {
    let mut p = project();
    let from = Label::parse("ui").unwrap();
    let to = Label::parse("front").unwrap();
    let renamed = crate::edit::relabel(&mut p, &from, &to).unwrap();
    assert_eq!(renamed.tasks, 2);
    assert_eq!(field(&p, "T-1", "labels"), json!(["front"]));
    assert_eq!(field(&p, "T-3", "labels"), json!(["front", "api"]));
    assert_eq!(field(&p, "T-2", "labels"), json!(["api"]));
    let none = Label::parse("gone").unwrap();
    assert!(crate::edit::relabel(&mut p, &none, &to).is_err());
}

#[test]
fn a_release_rename_reaches_its_tasks_and_the_sprints_delivering_to_it() {
    let mut p = project();
    let from = ReleaseId::parse("r1").unwrap();
    let to = ReleaseId::parse("r2").unwrap();
    let renamed = crate::releases::rename_release(&mut p, &from, &to).unwrap();
    assert_eq!((renamed.tasks, renamed.sprints), (1, 1));
    assert_eq!(field(&p, "T-1", "release"), json!("r2"));
    let record = &crate::test_reads::whole_record(&p);
    assert_eq!(json!(record)["meta"]["sprints"][0]["release"], json!("r2"));
}

#[test]
fn a_component_rename_and_a_types_follow_on_their_tasks() {
    let mut p = project();
    let renamed = crate::components::rename_component(
        &mut p,
        &ComponentId::parse("web").unwrap(),
        &ComponentId::parse("front").unwrap(),
    )
    .unwrap();
    assert_eq!(renamed.tasks, 1);
    assert_eq!(field(&p, "T-1", "components"), json!(["front"]));
    let from = atm_common::project_record::TermId::Type(TypeId::parse("feature").unwrap());
    let to = atm_common::project_record::TermId::Type(TypeId::parse("feat").unwrap());
    let term = crate::settings::rename_term(&mut p, &from, Some(&to), None).unwrap();
    assert_eq!(term.tasks, 2);
    assert_eq!(field(&p, "T-1", "type"), json!("feat"));
    assert_eq!(field(&p, "T-2", "type"), json!("bugfix"));
}

#[test]
fn a_sprints_tasks_are_moved_carried_and_freed_by_its_rules_through_change_sets() {
    let mut p = by_name(
        &json!([
            {"id": "T-1", "name": "a", "status": "todo", "type": "feature", "sprint": "S1"},
            {"id": "T-2", "name": "b", "status": "done", "type": "feature", "sprint": "S1"},
            {"id": "T-3", "name": "c", "status": "todo", "type": "feature"}
        ]),
        &json!({"sprints": [{"id": "S1", "state": "active"}]}),
    );
    let s2 = SprintId::parse("S2").unwrap();
    crate::sprints::add_sprint(
        &mut p,
        Some(&s2),
        &crate::sprints::SprintEdit::default(),
        None,
    )
    .unwrap();
    let to_s2 = crate::sprints::SprintDestination::Sprint(s2.clone());
    let moved = crate::sprints::move_tasks(&mut p, &[TaskId::parse("T-3").unwrap()], &to_s2);
    assert_eq!(moved.unwrap().len(), 1);
    assert_eq!(field(&p, "T-3", "sprint"), json!("S2"));
    let s1 = SprintId::parse("S1").unwrap();
    let backlog = crate::sprints::SprintDestination::Backlog;
    let closed = crate::sprints::close_sprint(&mut p, &s1, Some(&backlog), None, false).unwrap();
    assert_eq!(closed.report.carried, ["T-1"]);
    assert_eq!(field(&p, "T-1", "sprint"), Value::Null);
    assert_eq!(field(&p, "T-2", "sprint"), json!("S1"));
    let deleted = crate::sprints::delete_sprint(&mut p, &s2, None, false).unwrap();
    assert_eq!(deleted.moved, [Some(TaskId::parse("T-3").unwrap())]);
    assert_eq!(field(&p, "T-3", "sprint"), Value::Null);
}

#[test]
fn a_settings_change_writes_the_settings_and_leaves_every_task_as_it_was() {
    let mut p = project();
    let before: Vec<Value> = ["T-1", "T-2", "T-3"]
        .iter()
        .map(|id| json!(p.data().task(&TaskId::parse(id).unwrap()).unwrap()))
        .collect();
    let sprint = SprintId::parse("S1").unwrap();
    crate::sprints::start_sprint(&mut p, &sprint).unwrap();
    crate::settings::set_project_key(&mut p, &atm_common::ProjectKey::parse("NEW").unwrap())
        .unwrap();
    let given = crate::settings::ensure_project_id(&mut p).unwrap();
    assert_eq!(given, None, "the key's write gave the project its ID");
    let record = &crate::test_reads::whole_record(&p);
    assert_eq!(
        json!(record)["meta"]["sprints"][0]["state"],
        json!("active")
    );
    assert_eq!(json!(record)["meta"]["key"], json!("NEW"));
    assert!(json!(record)["meta"]["id"].is_string());
    let after: Vec<Value> = ["T-1", "T-2", "T-3"]
        .iter()
        .map(|id| json!(p.data().task(&TaskId::parse(id).unwrap()).unwrap()))
        .collect();
    assert_eq!(after, before);
    assert!(crate::sprints::start_sprint(&mut p, &sprint).is_err());
}
