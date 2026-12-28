use atm_common::{Claim, Error, Instant, Release, Sprint, Task, TaskId};
use atm_db::{Dao, MemoryStore, Query, SharedMemoryStore, TaskStore};
use serde_json::{Value, json};

use super::{ClaimChange, FieldChanges, RecordWrite, write_records};
use crate::runtime::MemoryRuntime;

const ONE: &str = "01a00000-0000-7000-8000-000000000001";
const TWO: &str = "01a00000-0000-7000-8000-000000000002";
const NEW: &str = "01a00000-0000-7000-8000-000000000003";

fn id(text: &str) -> TaskId {
    TaskId::parse(text).unwrap()
}

fn record<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn with<T: serde::Serialize + serde::de::DeserializeOwned>(
    held: &T,
    fields: &[(&str, Value)],
) -> T {
    let mut value = serde_json::to_value(held).unwrap();
    for (field, set) in fields {
        value[*field] = set.clone();
    }
    record(value)
}

fn tasks() -> MemoryStore {
    let tasks = vec![
        record(json!({"id": ONE, "name": "One", "status": "todo"})),
        record(json!({"id": TWO, "name": "Two", "status": "todo"})),
    ];
    let meta =
        json!({"id": "p1", "key": "REF", "sprints": [{"id": "A"}], "releases": [{"id": "1.0"}]});
    MemoryStore::new(tasks, vec![], meta.as_object().unwrap()).unwrap()
}

fn store() -> TaskStore {
    SharedMemoryStore::new(tasks()).open()
}

fn task(store: &TaskStore, at: &str) -> Option<Task> {
    store.task_dao().unwrap().read(&id(at)).unwrap()
}

fn status_of(task: &Task) -> Option<&str> {
    task.status().map(atm_common::StatusId::as_str)
}

fn names(store: &TaskStore) -> Vec<String> {
    let mut names: Vec<String> = crate::pages::every(&store.task_dao().unwrap(), &Query::new())
        .unwrap()
        .iter()
        .filter_map(|t| t.name().map(String::from))
        .collect();
    names.sort();
    names
}

fn update(store: &TaskStore, at: &str, fields: &[(&str, Value)]) -> RecordWrite {
    let read = task(store, at).unwrap();
    RecordWrite::UpdateTask(
        id(at),
        FieldChanges::between(&read, &with(&read, fields)).unwrap(),
    )
}

fn written_elsewhere(store: &TaskStore, at: &str, fields: &[(&str, Value)]) {
    let held = task(store, at).unwrap();
    store
        .task_dao()
        .unwrap()
        .update(&with(&held, fields))
        .unwrap();
}

#[test]
fn field_changes_name_the_fields_that_differ_with_what_each_held_when_read() {
    let read: Task = record(json!({"id": ONE, "name": "One", "status": "todo"}));
    assert!(FieldChanges::between(&read, &read).unwrap().is_empty());
    let after = with(
        &read,
        &[("name", json!("Renamed")), ("status", Value::Null)],
    );
    let changes = FieldChanges::between(&read, &after).unwrap();
    let named: Vec<(&str, Option<&Value>, Option<&Value>)> = changes
        .changes
        .iter()
        .map(|c| (c.field.as_str(), c.read.as_ref(), c.value.as_ref()))
        .collect();
    assert_eq!(
        named,
        [
            ("name", Some(&json!("One")), Some(&json!("Renamed"))),
            ("status", Some(&json!("todo")), None),
        ]
    );
}

#[test]
fn an_update_sets_its_fields_on_the_record_as_it_is_keeping_what_another_write_changed() {
    let store = store();
    let rename = update(&store, ONE, &[("name", json!("Renamed"))]);
    written_elsewhere(&store, ONE, &[("status", json!("done"))]);
    write_records(&store, &[rename]).unwrap();
    let one = task(&store, ONE).unwrap();
    assert_eq!(
        (one.name(), status_of(&one)),
        (Some("Renamed"), Some("done"))
    );
}

#[test]
fn an_update_whose_fields_hold_its_values_already_is_done() {
    let store = store();
    let rename = update(&store, ONE, &[("name", json!("Renamed"))]);
    write_records(&store, std::slice::from_ref(&rename)).unwrap();
    written_elsewhere(&store, ONE, &[("status", json!("done"))]);
    write_records(&store, &[rename]).unwrap();
    let one = task(&store, ONE).unwrap();
    assert_eq!(
        (one.name(), status_of(&one)),
        (Some("Renamed"), Some("done"))
    );
}

#[test]
fn an_update_of_a_field_another_write_set_since_is_a_conflict_that_writes_nothing() {
    let store = store();
    let mine = update(
        &store,
        ONE,
        &[("name", json!("Mine")), ("status", json!("done"))],
    );
    written_elsewhere(&store, ONE, &[("name", json!("Theirs"))]);
    let refused = write_records(&store, &[mine]).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert!(refused.to_string().contains("name"), "{refused}");
    let one = task(&store, ONE).unwrap();
    assert_eq!(
        (one.name(), status_of(&one)),
        (Some("Theirs"), Some("todo"))
    );
}

#[test]
fn two_writes_never_clash_on_when_and_by_whom_and_the_later_one_says_it() {
    let store = store();
    let at = |text: &str| json!(Instant::parse(text).unwrap().to_string());
    let mine = update(
        &store,
        ONE,
        &[
            ("name", json!("Mine")),
            ("updated_at", at("2026-12-28T10:00:00Z")),
        ],
    );
    written_elsewhere(
        &store,
        ONE,
        &[
            ("status", json!("done")),
            ("updated_at", at("2026-12-28T09:00:00Z")),
        ],
    );
    write_records(&store, &[mine]).unwrap();
    let one = serde_json::to_value(task(&store, ONE).unwrap()).unwrap();
    assert_eq!(
        (&one["name"], &one["status"], &one["updated_at"]),
        (&json!("Mine"), &json!("done"), &at("2026-12-28T10:00:00Z"))
    );
}

#[test]
fn an_update_of_a_record_gone_since_is_a_conflict() {
    let store = store();
    let rename = update(&store, TWO, &[("name", json!("Renamed"))]);
    store.task_dao().unwrap().delete(&id(TWO)).unwrap();
    let refused = write_records(&store, &[rename]).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
}

#[test]
fn a_create_carries_its_id_so_writing_it_again_makes_no_second_record() {
    let store = store();
    let made = RecordWrite::CreateTask(record(json!({"id": NEW, "name": "New"})));
    write_records(&store, std::slice::from_ref(&made)).unwrap();
    write_records(&store, &[made]).unwrap();
    assert_eq!(names(&store), ["New", "One", "Two"]);
    let nameless = RecordWrite::CreateTask(record(json!({"name": "No ID"})));
    let refused = write_records(&store, &[nameless]).unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
}

#[test]
fn a_create_of_an_id_another_record_holds_is_a_conflict() {
    let store = store();
    let made = RecordWrite::CreateTask(record(json!({"id": ONE, "name": "Not one"})));
    let refused = write_records(&store, &[made]).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(names(&store), ["One", "Two"]);
}

#[test]
fn a_delete_of_what_is_gone_is_done() {
    let store = store();
    let gone = [
        RecordWrite::RemoveTask(id(TWO)),
        RecordWrite::DeleteSprint(atm_common::SprintId::parse("A").unwrap()),
    ];
    write_records(&store, &gone).unwrap();
    write_records(&store, &gone).unwrap();
    assert_eq!(names(&store), ["One"]);
    assert_eq!(
        crate::pages::every(&store.sprint_dao().unwrap(), &Query::new()).unwrap(),
        []
    );
}

#[test]
fn sprints_and_releases_are_made_and_changed_field_by_field_and_made_once() {
    let store = store();
    let sprint: Sprint = record(json!({"id": "B", "goal": "Ship"}));
    let release: Release = record(json!({"id": "2.0"}));
    let held: Release = store
        .release_dao()
        .unwrap()
        .read(&atm_common::ReleaseId::parse("1.0").unwrap())
        .unwrap()
        .unwrap();
    let writes = [
        RecordWrite::CreateSprint(sprint.clone()),
        RecordWrite::CreateRelease(release),
        RecordWrite::UpdateRelease(
            held.id().clone(),
            FieldChanges::between(&held, &with(&held, &[("name", json!("First"))])).unwrap(),
        ),
    ];
    write_records(&store, &writes).unwrap();
    write_records(&store, &writes).unwrap();
    let sprints = crate::pages::every(&store.sprint_dao().unwrap(), &Query::new()).unwrap();
    let releases = crate::pages::every(&store.release_dao().unwrap(), &Query::new()).unwrap();
    assert_eq!(
        sprints.iter().map(|s| s.id().as_str()).collect::<Vec<_>>(),
        ["A", "B"]
    );
    assert_eq!(
        serde_json::to_value(&releases).unwrap(),
        json!([{"id": "1.0", "name": "First"}, {"id": "2.0"}])
    );
}

#[test]
fn the_project_is_changed_field_by_field() {
    let store = store();
    let dao = store.project_dao().unwrap();
    let held = crate::pages::every(&dao, &Query::new()).unwrap().remove(0);
    let renamed = with(&held, &[("project", json!("Renamed"))]);
    let write = RecordWrite::UpdateProject(
        held.id().unwrap().clone(),
        FieldChanges::between(&held, &renamed).unwrap(),
    );
    write_records(&store, std::slice::from_ref(&write)).unwrap();
    write_records(&store, &[write]).unwrap();
    let kept = crate::pages::every(&dao, &Query::new()).unwrap().remove(0);
    assert_eq!(serde_json::to_value(&kept).unwrap()["project"], "Renamed");
}

#[test]
fn the_writes_go_project_first_then_sprints_and_releases_then_tasks_then_sprints_deleted() {
    let sprint = |name: &str| atm_common::SprintId::parse(name).unwrap();
    let held: Task = record(json!({"id": ONE}));
    let changes = FieldChanges::between(&held, &with(&held, &[("name", json!("X"))])).unwrap();
    let project: atm_common::Project = record(json!({"id": "p1"}));
    let writes = [
        RecordWrite::DeleteSprint(sprint("A")),
        RecordWrite::RemoveTask(id(TWO)),
        RecordWrite::UpdateTask(id(ONE), changes.clone()),
        RecordWrite::UpdateTask(id(TWO), changes),
        RecordWrite::CreateTask(Box::new(held)),
        RecordWrite::CreateSprint(record(json!({"id": "B"}))),
        RecordWrite::UpdateProject(
            project.id().unwrap().clone(),
            FieldChanges::between(&project, &project).unwrap(),
        ),
    ];
    let mut ordered: Vec<&RecordWrite> = writes.iter().collect();
    ordered.sort_by_key(|write| write.rank());
    let kinds: Vec<String> = ordered
        .iter()
        .map(|write| match write {
            RecordWrite::UpdateTask(at, _) => format!("UpdateTask {}", &at.as_str()[35..]),
            other => format!("{other:?}").split('(').next().unwrap().to_owned(),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "UpdateProject",
            "CreateSprint",
            "CreateTask",
            "UpdateTask 1",
            "UpdateTask 2",
            "RemoveTask",
            "DeleteSprint"
        ]
    );
}

#[test]
fn a_batch_stopped_halfway_is_finished_by_writing_it_again_with_no_duplicates() {
    let store = store();
    let writes = [
        RecordWrite::CreateTask(record(json!({"id": NEW, "name": "New"}))),
        update(&store, ONE, &[("status", json!("done"))]),
        RecordWrite::RemoveTask(id(TWO)),
    ];
    write_records(&store, &writes[..2]).unwrap();
    write_records(&store, &writes).unwrap();
    assert_eq!(names(&store), ["New", "One"]);
    let one = task(&store, ONE).unwrap();
    assert_eq!(status_of(&one), Some("done"));
}

#[test]
fn a_project_writes_the_records_then_the_claims_to_its_local_record() {
    let mut project = MemoryRuntime::of(tasks()).open("p1");
    let at = Instant::parse("2026-12-28T10:00:00Z").unwrap();
    let agent = atm_common::Actor::from("claude:a");
    let claim = Claim::new(&id(ONE), Some(&agent), (None, None), at, at);
    let read = project.read_task(&id(ONE)).unwrap().unwrap();
    let started = with(&read, &[("status", json!("in_progress"))]);
    let writes = [RecordWrite::UpdateTask(
        id(ONE),
        FieldChanges::between(&read, &started).unwrap(),
    )];
    project
        .write_records(&writes, &[ClaimChange::Set(id(ONE), claim.clone())])
        .unwrap();
    assert_eq!(project.local_record().read().claim(&id(ONE)), Some(claim));
    let one = project.read_task(&id(ONE)).unwrap().unwrap();
    assert_eq!(status_of(&one), Some("in_progress"));
    project
        .write_records(&[], &[ClaimChange::Remove(id(ONE))])
        .unwrap();
    project.write_records(&[], &[]).unwrap();
    assert_eq!(project.local_record().read().claim(&id(ONE)), None);
}
