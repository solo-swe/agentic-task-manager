use atm_common::{Collection, Task, TaskId};
use atm_db::{MemoryStore, Query};
use serde_json::{Map, Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn task(stored: Value) -> Task {
    serde_json::from_value(stored).expect("a task")
}

fn item(id: &str) -> Task {
    let mut item = task(json!({ "id": id }));
    item.set_collection(Collection::Inbox);
    item
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn project() -> Project {
    let working = vec![
        task(json!({"id": "T-1", "dependencies": ["T-2"]})),
        task(json!({"id": "T-2", "status": "skipped", "duplicate_of": "T-3"})),
        task(json!({"id": "T-3", "status": "done"})),
        item("I-1"),
    ];
    let mut archived_item = item("I-0");
    archived_item.set_collection(Collection::Inbox);
    let archive = vec![task(json!({"id": "T-0"})), archived_item];
    let store = MemoryStore::new(working, archive, &Map::new()).unwrap();
    MemoryRuntime::of(store).open("p1")
}

fn ids(tasks: &[Task]) -> Vec<String> {
    tasks
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

#[test]
fn each_read_keeps_to_its_collection() {
    let project = project();
    let tasks = project.data();
    let inbox = project.collection_data(Collection::Inbox).unwrap();
    assert_eq!(
        ids(&tasks.tasks(&Query::new()).unwrap()),
        ["T-1", "T-2", "T-3"]
    );
    assert_eq!(ids(&inbox.tasks(&Query::new()).unwrap()), ["I-1"]);
    assert!(tasks.task(&tid("I-1")).unwrap().is_none());
    assert!(inbox.task(&tid("I-1")).unwrap().is_some());
    assert_eq!(
        ids(&tasks.tasks_with_ids(&[tid("T-1"), tid("I-1")]).unwrap()),
        ["T-1"]
    );
    assert_eq!(ids(&tasks.archived_tasks().unwrap()), ["T-0"]);
    assert_eq!(ids(&inbox.archived_tasks().unwrap()), ["I-0"]);
    assert!(tasks.archived_task(&tid("I-0")).unwrap().is_none());
    assert!(inbox.archived_task(&tid("I-0")).unwrap().is_some());
}

#[test]
fn the_inbox_has_its_own_vocabulary_and_settings_and_no_sprint_counts() {
    let project = project();
    let tasks = project.data();
    let inbox = project.collection_data(Collection::Inbox).unwrap();
    assert_eq!(tasks.vocabulary().unwrap().collection, Collection::Tasks);
    assert_eq!(inbox.vocabulary().unwrap().collection, Collection::Inbox);
    assert_eq!(inbox.collection(), Collection::Inbox);
    assert!(inbox.sprint_counts().is_none());
}

#[test]
fn the_inbox_holds_the_projects_settings_as_its_own_collection_without_a_next_number() {
    let project = project();
    let settings: atm_common::Project =
        serde_json::from_value(json!({"project": "Demo", "key": "DEM", "next_number": 7})).unwrap();
    assert_eq!(project.data().settings(&settings), settings);
    let inbox = project
        .collection_data(Collection::Inbox)
        .unwrap()
        .settings(&settings);
    assert_eq!(inbox.collection(), Collection::Inbox);
    assert_eq!(inbox.key(), settings.key());
    assert_eq!(
        serde_json::to_value(&inbox).unwrap(),
        json!({"project": "Demo", "key": "DEM", "collection": "inbox"})
    );
}

#[test]
fn the_dependencies_rules_look_up_are_those_named_and_what_they_duplicate() {
    let project = project();
    let tasks = project.data();
    let first = tasks.task(&tid("T-1")).unwrap().unwrap();
    assert_eq!(
        ids(&tasks.dependencies_of(std::slice::from_ref(&first)).unwrap()),
        ["T-2", "T-3"]
    );
    assert_eq!(
        ids(&tasks.dependencies_of(&[]).unwrap()),
        Vec::<String>::new()
    );
}
