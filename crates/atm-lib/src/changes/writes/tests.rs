use atm_common::{Claim, Error, Instant, Release, Sprint, Task, TaskId};
use atm_db::TaskPlace::{Archive, Working};
use atm_db::{Dao, MemoryStore, Query, SharedMemoryStore, TaskStore};
use serde_json::{Value, json};

use super::{ClaimChange, FieldChanges, RecordWrite, WriteOrigin, write_records, write_stamped};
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
        Working,
        id(at),
        FieldChanges::between(&read, &with(&read, fields)),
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
fn field_changes_name_the_fields_that_differ_in_the_order_the_record_declares_them() {
    use atm_common::RecordFields;
    let read: Task = record(json!({"id": ONE, "name": "One", "status": "todo"}));
    assert!(FieldChanges::between(&read, &read).is_empty());
    let after = with(
        &read,
        &[("status", Value::Null), ("name", json!("Renamed"))],
    );
    let changes = FieldChanges::between(&read, &after);
    let named: Vec<&str> = changes
        .fields()
        .iter()
        .map(|field| Task::field_name(*field))
        .collect();
    assert_eq!(named, ["name", "status"]);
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
    let made = RecordWrite::CreateTask(Working, record(json!({"id": NEW, "name": "New"})));
    write_records(&store, std::slice::from_ref(&made)).unwrap();
    write_records(&store, &[made]).unwrap();
    assert_eq!(names(&store), ["New", "One", "Two"]);
    let nameless = RecordWrite::CreateTask(Working, record(json!({"name": "No ID"})));
    let refused = write_records(&store, &[nameless]).unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
}

#[test]
fn a_create_of_an_id_another_record_holds_is_a_conflict() {
    let store = store();
    let made = RecordWrite::CreateTask(Working, record(json!({"id": ONE, "name": "Not one"})));
    let refused = write_records(&store, &[made]).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(names(&store), ["One", "Two"]);
}

#[test]
fn a_delete_of_what_is_gone_is_done() {
    let store = store();
    let gone = [
        RecordWrite::RemoveTask(Working, id(TWO)),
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
            FieldChanges::between(&held, &with(&held, &[("name", json!("First"))])),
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

fn held_project(store: &TaskStore) -> Option<atm_common::Project> {
    crate::pages::every(&store.project_dao().unwrap(), &Query::new())
        .unwrap()
        .into_iter()
        .next()
}

#[test]
fn a_project_without_an_id_gains_one_the_first_time_it_is_written_and_none_is_given_for_nothing() {
    let meta = json!({"key": "REF"});
    let store = SharedMemoryStore::new(
        MemoryStore::new(vec![], vec![], meta.as_object().unwrap()).unwrap(),
    )
    .open();
    let read = held_project(&store).unwrap();
    assert_eq!(read.id(), None);
    assert_eq!(RecordWrite::project_update(&read, &read), None);
    let renamed = with(&read, &[("project", json!("Named"))]);
    let write = RecordWrite::project_update(&read, &renamed).unwrap();
    let RecordWrite::UpdateProject(given, _) = &write else {
        panic!("a project update: {write:?}");
    };
    write_records(&store, std::slice::from_ref(&write)).unwrap();
    write_records(&store, std::slice::from_ref(&write)).unwrap();
    let kept = held_project(&store).unwrap();
    assert_eq!(kept.id(), Some(given));
    assert_eq!(kept.project_name(), Some("Named"));
}

#[test]
fn a_store_with_no_settings_yet_is_given_them() {
    let store = SharedMemoryStore::new(
        MemoryStore::new(
            vec![record(json!({"id": ONE}))],
            vec![],
            &serde_json::Map::new(),
        )
        .unwrap(),
    )
    .open();
    assert_eq!(held_project(&store), None);
    let named: atm_common::Project = record(json!({"project": "Named"}));
    let write = RecordWrite::project_update(&atm_common::Project::default(), &named).unwrap();
    write_records(&store, &[write]).unwrap();
    assert_eq!(held_project(&store).unwrap().project_name(), Some("Named"));
}

#[test]
fn a_project_whose_id_changed_since_it_was_read_is_not_written() {
    let store = store();
    let read = held_project(&store).unwrap();
    let other: atm_common::Project = record(json!({"id": "other", "project": "Other"}));
    let write =
        RecordWrite::project_update(&other, &with(&other, &[("project", json!("X"))])).unwrap();
    let refused = write_records(&store, &[write]).unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(held_project(&store), Some(read));
}

fn kinds(writes: &[RecordWrite]) -> Vec<String> {
    writes
        .iter()
        .map(|write| match write {
            RecordWrite::CreateTask(place, task) => {
                format!("CreateTask {place:?} {}", task.name().unwrap_or_default())
            }
            RecordWrite::UpdateTask(place, id, _) => {
                format!("UpdateTask {place:?} {}", &id.as_str()[35..])
            }
            RecordWrite::RemoveTask(place, id) => {
                format!("RemoveTask {place:?} {}", &id.as_str()[35..])
            }
            RecordWrite::UpdateProject(..) => "UpdateProject".into(),
            RecordWrite::CreateSprint(s) => format!("CreateSprint {}", s.id().as_str()),
            RecordWrite::UpdateSprint(id, _) => format!("UpdateSprint {}", id.as_str()),
            RecordWrite::RenameSprint(from, s) => {
                format!("RenameSprint {} {}", from.as_str(), s.id().as_str())
            }
            RecordWrite::DeleteSprint(id) => format!("DeleteSprint {}", id.as_str()),
            RecordWrite::CreateRelease(r) => format!("CreateRelease {}", r.id().as_str()),
            RecordWrite::UpdateRelease(id, _) => format!("UpdateRelease {}", id.as_str()),
            RecordWrite::DeleteRelease(id) => format!("DeleteRelease {}", id.as_str()),
        })
        .collect()
}

#[test]
fn a_decided_record_is_written_as_what_differs_from_the_record_read_its_counters_aside() {
    use super::record_writes;
    use atm_common::{Collection, ProjectRecord};
    let read: ProjectRecord = record(json!({
        "meta": {"id": "p1", "key": "REF", "next_number": 3,
                 "sprints": [{"id": "A"}, {"id": "B"}], "releases": [{"id": "1.0"}, {"id": "2.0"}]},
        "tasks": [{"id": ONE, "name": "One"}, {"id": TWO, "name": "Two"}]
    }));
    assert_eq!(record_writes(&read, &read, Collection::Tasks).unwrap(), []);
    let mut counted = read.clone();
    counted.set_next_number(9);
    assert_eq!(
        record_writes(&read, &counted, Collection::Tasks).unwrap(),
        [],
        "the store keeps the counter"
    );
    let decided: ProjectRecord = record(json!({
        "meta": {"id": "p1", "key": "NEW", "next_number": 4,
                 "sprints": [{"id": "A", "goal": "Ship"}, {"id": "C"}],
                 "releases": [{"id": "1.0", "name": "First"}, {"id": "3.0"}]},
        "tasks": [{"id": ONE, "name": "Renamed"}, {"id": NEW, "name": "New"}]
    }));
    let writes = record_writes(&read, &decided, Collection::Tasks).unwrap();
    assert_eq!(
        kinds(&writes),
        [
            "UpdateProject",
            "UpdateSprint A",
            "RenameSprint B C",
            "UpdateRelease 1.0",
            "CreateRelease 3.0",
            "DeleteRelease 2.0",
            "UpdateTask Working 1",
            "CreateTask Working New",
            "RemoveTask Working 2"
        ]
    );
    let refused = record_writes(&read, &decided, Collection::Inbox).unwrap_err();
    assert!(refused.to_string().contains("inbox"), "{refused}");
}

#[test]
fn a_sprint_made_where_one_went_is_a_rename_the_same_name_first_gone_before_made() {
    use super::record_writes;
    use atm_common::{Collection, ProjectRecord};
    let read: ProjectRecord = record(json!({
        "meta": {"id": "p1", "sprints": [{"id": "B"}, {"id": "A"}, {"id": "D"}]}, "tasks": []
    }));
    let decided: ProjectRecord = record(json!({
        "meta": {"id": "p1", "sprints": [{"id": "a"}, {"id": "C"}, {"id": "E"}, {"id": "F"}]},
        "tasks": []
    }));
    let writes = record_writes(&read, &decided, Collection::Tasks).unwrap();
    assert_eq!(
        kinds(&writes),
        [
            "RenameSprint A a",
            "RenameSprint B C",
            "RenameSprint D E",
            "CreateSprint F"
        ]
    );
    let fewer: ProjectRecord = record(json!({
        "meta": {"id": "p1", "sprints": [{"id": "C"}]}, "tasks": []
    }));
    assert_eq!(
        kinds(&record_writes(&read, &fewer, Collection::Tasks).unwrap()),
        ["RenameSprint B C", "DeleteSprint A", "DeleteSprint D"]
    );
    let store = store();
    let rename = [RecordWrite::RenameSprint(
        atm_common::SprintId::parse("A").unwrap(),
        record(json!({"id": "a"})),
    )];
    write_records(&store, &rename).unwrap();
    write_records(&store, &rename).unwrap();
    let sprints = crate::pages::every(&store.sprint_dao().unwrap(), &Query::new()).unwrap();
    assert_eq!(
        sprints.iter().map(|s| s.id().as_str()).collect::<Vec<_>>(),
        ["a"]
    );
}

#[test]
fn the_archived_tasks_decided_are_written_to_the_archive_each_gone_one_removed_once() {
    use super::archive_writes;
    let read: Vec<Task> = vec![
        record(json!({"id": ONE, "name": "One"})),
        record(json!({"id": TWO, "name": "Two"})),
        record(json!({"id": TWO, "name": "Two again"})),
    ];
    let decided: Vec<Task> = vec![
        record(json!({"id": ONE, "name": "Renamed"})),
        record(json!({"id": NEW, "name": "New"})),
    ];
    assert_eq!(
        kinds(&archive_writes(&read, &decided).unwrap()),
        [
            "UpdateTask Archive 1",
            "CreateTask Archive New",
            "RemoveTask Archive 2"
        ]
    );
    let nameless: Vec<Task> = vec![record(json!({"name": "No ID"}))];
    assert!(archive_writes(&[], &nameless).is_err(), "made without one");
    assert_eq!(
        archive_writes(&nameless, &nameless).unwrap(),
        [],
        "left as it was"
    );
}

#[test]
fn a_task_moved_into_the_archive_and_back_is_made_in_one_place_before_it_leaves_the_other() {
    let store = SharedMemoryStore::new(tasks()).open();
    let one = task(&store, ONE).unwrap();
    let archiving = [
        RecordWrite::RemoveTask(Working, id(ONE)),
        RecordWrite::CreateTask(Archive, Box::new(one.clone())),
    ];
    write_records(&store, &archiving[1..]).unwrap();
    write_records(&store, &archiving).unwrap();
    assert_eq!(task(&store, ONE), None);
    let archived = store.archive_dao().unwrap().read(&id(ONE)).unwrap();
    assert_eq!(archived, Some(one.clone()));
    let renamed = with(&one, &[("name", json!("Archived one"))]);
    let back = [
        RecordWrite::UpdateTask(Archive, id(ONE), FieldChanges::between(&one, &renamed)),
        RecordWrite::RemoveTask(Archive, id(ONE)),
        RecordWrite::CreateTask(Working, Box::new(one)),
    ];
    write_records(&store, &back[..1]).unwrap();
    assert_eq!(
        store
            .archive_dao()
            .unwrap()
            .read(&id(ONE))
            .unwrap()
            .and_then(|t| t.name().map(String::from)),
        Some("Archived one".into())
    );
    write_records(&store, &back[1..]).unwrap();
    assert!(task(&store, ONE).is_some());
    assert_eq!(store.archive_dao().unwrap().read(&id(ONE)).unwrap(), None);
}

#[test]
fn the_project_is_changed_field_by_field() {
    let store = store();
    let dao = store.project_dao().unwrap();
    let held = crate::pages::every(&dao, &Query::new()).unwrap().remove(0);
    let renamed = with(&held, &[("project", json!("Renamed"))]);
    let write = RecordWrite::UpdateProject(
        held.id().unwrap().clone(),
        FieldChanges::between(&held, &renamed),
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
    let changes = FieldChanges::between(&held, &with(&held, &[("name", json!("X"))]));
    let project: atm_common::Project = record(json!({"id": "p1"}));
    let writes = [
        RecordWrite::DeleteSprint(sprint("A")),
        RecordWrite::RemoveTask(Working, id(TWO)),
        RecordWrite::UpdateTask(Working, id(ONE), changes.clone()),
        RecordWrite::UpdateTask(Archive, id(TWO), changes),
        RecordWrite::CreateTask(Working, Box::new(held)),
        RecordWrite::CreateSprint(record(json!({"id": "B"}))),
        RecordWrite::UpdateProject(
            project.id().unwrap().clone(),
            FieldChanges::between(&project, &project),
        ),
    ];
    let mut ordered: Vec<&RecordWrite> = writes.iter().collect();
    ordered.sort_by_key(|write| write.rank());
    let kinds: Vec<String> = ordered
        .iter()
        .map(|write| match write {
            RecordWrite::UpdateTask(_, at, _) => format!("UpdateTask {}", &at.as_str()[35..]),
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
        RecordWrite::CreateTask(Working, record(json!({"id": NEW, "name": "New"}))),
        update(&store, ONE, &[("status", json!("done"))]),
        RecordWrite::RemoveTask(Working, id(TWO)),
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
        Working,
        id(ONE),
        FieldChanges::between(&read, &started),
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

fn origin(seconds: i64) -> WriteOrigin {
    WriteOrigin {
        at: Instant::from_unix_seconds(seconds),
        replica: atm_common::ReplicaId::parse("b2").unwrap(),
    }
}

fn clocks_of(task: &Task) -> Value {
    serde_json::to_value(task).unwrap()["clocks"].clone()
}

#[test]
fn a_stamped_update_should_clock_the_fields_it_sets_after_every_clock_its_task_holds() {
    let store = store();
    written_elsewhere(&store, ONE, &[("clocks", json!({"status": "9000.2@c3"}))]);
    let rename = update(&store, ONE, &[("name", json!("Renamed"))]);
    write_stamped(&store, &[rename], &origin(5)).unwrap();
    assert_eq!(
        clocks_of(&task(&store, ONE).unwrap()),
        json!({"status": "9000.2@c3", "name": "9000.3@b2"})
    );
}

#[test]
fn a_clock_far_ahead_should_be_the_latest_of_the_tasks_written_when_more_than_a_minute_ahead() {
    let clocked = |clock: &str| -> Task {
        record(json!({"id": TWO, "name": "Two", "clocks": {"name": clock}}))
    };
    let made = |clock| RecordWrite::CreateTask(Working, Box::new(clocked(clock)));
    let changed = |clock| {
        let read = clocked(clock);
        RecordWrite::UpdateTask(
            Working,
            id(TWO),
            FieldChanges::between(&read, &with(&read, &[("name", json!("Other"))])),
        )
    };
    let now = Instant::from_unix_seconds(10);
    let ahead = Some(super::FarClock {
        clock: atm_common::hlc::Hlc::parse("200000.0@aa").unwrap(),
        task: id(TWO),
    });
    assert_eq!(super::clock_far_ahead(&[made("200000.0@aa")], now), ahead);
    assert_eq!(
        super::clock_far_ahead(&[changed("200000.0@aa")], now),
        ahead
    );
    assert_eq!(
        super::clock_far_ahead(&[changed("70000.0@aa"), made("200000.0@aa")], now),
        ahead,
        "the latest"
    );
    assert_eq!(
        super::clock_far_ahead(&[changed("70000.0@aa")], now),
        None,
        "a minute ahead"
    );
    assert_eq!(
        super::clock_far_ahead(&[RecordWrite::RemoveTask(Working, id(TWO))], now),
        None
    );
    assert_eq!(super::clock_far_ahead(&[], now), None);
}

struct ChangedBetweenReadAndWrite<D> {
    dao: D,
    refusals: u32,
}

impl<D: Dao<Task, Id = TaskId>> Dao<Task> for ChangedBetweenReadAndWrite<D> {
    type Id = TaskId;
    type Position = D::Position;

    fn create(&mut self, record: &Task) -> atm_common::Result<Task> {
        self.dao.create(record)
    }

    fn read(&self, id: &TaskId) -> atm_common::Result<Option<Task>> {
        self.dao.read(id)
    }

    fn update(&mut self, record: &Task) -> atm_common::Result<Task> {
        if self.refusals > 0 {
            self.refusals -= 1;
            return Err(Error::Conflict("changed since it was read".into()));
        }
        self.dao.update(record)
    }

    fn delete(&mut self, id: &TaskId) -> atm_common::Result<()> {
        self.dao.delete(id)
    }

    fn list(
        &self,
        query: &Query,
        after: Option<&Self::Position>,
    ) -> atm_common::Result<atm_db::Page<Task, Self::Position>> {
        self.dao.list(query, after)
    }

    fn count(
        &self,
        query: &Query,
        by: Option<atm_db::Field>,
    ) -> atm_common::Result<atm_db::FieldCounts> {
        self.dao.count(query, by)
    }

    fn changes(
        &self,
        since: &atm_common::ChangeCursor,
    ) -> atm_common::Result<atm_db::ChangeBatch<Task, TaskId>> {
        self.dao.changes(since)
    }
}

#[test]
fn a_deletion_another_write_came_between_should_be_tried_again_until_it_keeps_changing() {
    let store = store();
    let racing = |refusals| ChangedBetweenReadAndWrite {
        dao: store.task_dao().unwrap(),
        refusals,
    };
    let kept_changing = super::mark_deleted(racing(super::TRIES), &id(ONE), &origin(5));
    assert!(matches!(kept_changing, Err(Error::Conflict(m)) if m.contains("kept changing")));
    assert!(task(&store, ONE).is_some(), "nothing deleted");
    super::mark_deleted(racing(1), &id(ONE), &origin(5)).unwrap();
    assert_eq!(task(&store, ONE), None, "deleted on the second try");
}

#[test]
fn a_stamped_removal_should_keep_the_task_deleted_and_a_later_create_bring_it_back() {
    let store = store();
    let gone = [RecordWrite::RemoveTask(Working, id(TWO))];
    write_stamped(&store, &gone, &origin(5)).unwrap();
    write_stamped(&store, &gone, &origin(5)).unwrap();
    assert_eq!(task(&store, TWO), None);
    assert_eq!(names(&store), ["One"]);
    let moved_back: Task = record(json!({
        "id": TWO, "name": "Two", "status": "todo", "clocks": {"name": "1000.0@c3", "status": "1000.0@c3"}
    }));
    let back = [RecordWrite::CreateTask(Working, Box::new(moved_back))];
    write_records(&store, &back).unwrap();
    assert_eq!(
        names(&store),
        ["One"],
        "made again unstamped, its fields older than the deletion kept with the record"
    );
    write_stamped(&store, &back, &origin(6)).unwrap();
    assert_eq!(
        names(&store),
        ["One", "Two"],
        "back, its clocks older than the deletion"
    );
}

#[test]
fn a_stamped_update_another_write_set_already_should_change_no_clock() {
    let store = store();
    let rename = update(&store, ONE, &[("name", json!("Renamed"))]);
    written_elsewhere(&store, ONE, &[("name", json!("Renamed"))]);
    write_stamped(&store, &[rename], &origin(5)).unwrap();
    assert_eq!(clocks_of(&task(&store, ONE).unwrap()), Value::Null);
}

#[test]
fn a_stamped_create_should_clock_when_it_was_written_and_every_field_it_holds_a_moved_task_keeping_its_own()
 {
    let store = store();
    let made: Task = record(json!({"id": NEW, "name": "New", "status": "todo"}));
    let moved: Task = record(json!({
        "id": TWO, "name": "Two", "status": "done", "clocks": {"name": "1000.0@c3", "status": "2000.0@c3"}
    }));
    let writes = [
        RecordWrite::CreateTask(Working, Box::new(made)),
        RecordWrite::RemoveTask(Working, id(TWO)),
        RecordWrite::CreateTask(Archive, Box::new(moved)),
    ];
    write_stamped(&store, &writes, &origin(5)).unwrap();
    assert_eq!(
        clocks_of(&task(&store, NEW).unwrap()),
        json!({"id": "5000.0@b2", "name": "5000.0@b2", "status": "5000.0@b2", "updated_at": "5000.0@b2"})
    );
    let archived = store
        .archive_dao()
        .unwrap()
        .read(&id(TWO))
        .unwrap()
        .unwrap();
    assert_eq!(
        clocks_of(&archived),
        json!({"id": "5000.0@b2", "name": "1000.0@c3", "status": "2000.0@c3", "updated_at": "5000.0@b2"})
    );
}

#[test]
fn writes_unstamped_should_keep_the_records_as_recorded() {
    let store = store();
    let rename = update(&store, ONE, &[("name", json!("Renamed"))]);
    let made: Task = record(json!({"id": NEW, "name": "New"}));
    write_records(
        &store,
        &[rename, RecordWrite::CreateTask(Working, Box::new(made))],
    )
    .unwrap();
    assert_eq!(clocks_of(&task(&store, ONE).unwrap()), Value::Null);
    assert_eq!(clocks_of(&task(&store, NEW).unwrap()), Value::Null);
}

#[test]
fn a_project_should_stamp_its_writes_with_its_runtimes_clock_and_replica() {
    let mut project = MemoryRuntime::of(tasks()).open("p1");
    let read = project.read_task(&id(ONE)).unwrap().unwrap();
    let started = with(&read, &[("status", json!("in_progress"))]);
    let writes = [RecordWrite::UpdateTask(
        Working,
        id(ONE),
        FieldChanges::between(&read, &started),
    )];
    project.write_records(&writes, &[]).unwrap();
    let one = project.read_task(&id(ONE)).unwrap().unwrap();
    assert_eq!(
        clocks_of(&one),
        json!({"status": format!(
            "{}000.0@{}",
            MemoryRuntime::NOW.unix_seconds(),
            MemoryRuntime::REPLICA
        )})
    );
}
