use atm_common::{Collection, Task, TaskId};
use serde_json::{Map, json};

use super::StoreView;
use crate::interface::Dao;
use crate::record_query::Query;
use crate::{MemoryStore, SharedMemoryStore};

fn task(stored: serde_json::Value) -> Task {
    serde_json::from_value(stored).expect("a task")
}

fn both_collections() -> crate::TaskStore {
    let mut item = task(json!({"id": "I-1"}));
    item.set_collection(Collection::Inbox);
    SharedMemoryStore::new(
        MemoryStore::new(
            vec![task(json!({"id": "T-1"})), item, task(json!({"id": "T-2"}))],
            Vec::new(),
            &Map::new(),
        )
        .unwrap(),
    )
    .open()
}

fn listed(view: StoreView<'_>, query: &Query) -> Vec<String> {
    view.task_dao()
        .unwrap()
        .list(query, None)
        .unwrap()
        .entries
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

#[test]
fn a_views_list_holds_its_collections_tasks_only() {
    let store = both_collections();
    let tasks = StoreView::new(&store, Collection::Tasks);
    let inbox = StoreView::new(&store, Collection::Inbox);
    assert_eq!(tasks.collection(), Collection::Tasks);
    assert_eq!(listed(tasks, &Query::new()), ["T-1", "T-2"]);
    assert_eq!(listed(inbox, &Query::new()), ["I-1"]);
}

#[test]
fn a_views_list_keeps_the_querys_own_conditions() {
    let store = both_collections();
    let tasks = StoreView::new(&store, Collection::Tasks);
    let one = Query::new().eq(
        crate::record_query::Field::named("id"),
        crate::record_query::FieldValue::Text("T-2".into()),
    );
    assert_eq!(listed(tasks, &one), ["T-2"]);
}

#[test]
fn everything_else_passes_through_to_the_store() {
    let store = both_collections();
    let inbox = StoreView::new(&store, Collection::Inbox);
    let dao = inbox.task_dao().unwrap();
    let id = |text: &str| TaskId::parse(text).unwrap();
    assert!(
        dao.read(&id("T-1")).unwrap().is_some(),
        "read by its ID, whatever its collection"
    );
    assert!(inbox.store().exists());
    assert!(inbox.project_dao().is_ok());
}
