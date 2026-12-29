use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Collection, Result, Task, TaskId};
use serde_json::{Map, json};

use super::StoreView;
use crate::interface::Dao;
use crate::record_query::{Change, ChangeBatch, Page, Query};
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
fn a_views_count_counts_its_collections_tasks_only() {
    let store = both_collections();
    let count = |collection: Collection| {
        StoreView::new(&store, collection)
            .task_dao()
            .unwrap()
            .count(&Query::new(), None)
            .unwrap()
            .total()
    };
    assert_eq!(count(Collection::Tasks), ListCount::of_len(2));
    assert_eq!(count(Collection::Inbox), ListCount::of_len(1));
}

struct ChangedTasks(Vec<Change<Task, TaskId>>);

impl Dao<Task> for ChangedTasks {
    type Id = TaskId;
    type Position = ListCount;

    fn create(&mut self, record: &Task) -> Result<Task> {
        Ok(record.clone())
    }

    fn read(&self, _id: &TaskId) -> Result<Option<Task>> {
        Ok(None)
    }

    fn update(&mut self, record: &Task) -> Result<Task> {
        Ok(record.clone())
    }

    fn delete(&mut self, _id: &TaskId) -> Result<()> {
        Ok(())
    }

    fn list(&self, _query: &Query, _after: Option<&ListCount>) -> Result<Page<Task, ListCount>> {
        Ok(Page {
            entries: Vec::new(),
            next: None,
        })
    }

    fn count(
        &self,
        _query: &Query,
        _by: Option<crate::record_query::Field>,
    ) -> Result<crate::record_query::FieldCounts> {
        Ok(crate::record_query::FieldCounts::default())
    }

    fn changes(&self, _since: &ChangeCursor) -> Result<ChangeBatch<Task, TaskId>> {
        Ok(ChangeBatch {
            changes: self.0.clone(),
            cursor: ChangeCursor::of_text("next"),
        })
    }
}

#[test]
fn a_task_kept_in_another_collection_has_left_the_view() {
    let id = |text: &str| TaskId::parse(text).unwrap();
    let mut moved = task(json!({"id": "T-1"}));
    moved.set_collection(Collection::Inbox);
    let stayed = task(json!({"id": "T-2"}));
    let view = super::CollectionTaskDao {
        dao: ChangedTasks(vec![
            Change::Kept(moved),
            Change::Kept(stayed.clone()),
            Change::Removed(id("T-3")),
            Change::Reset,
        ]),
        collection: Collection::Tasks,
    };
    let batch = view.changes(&ChangeCursor::of_text("before")).unwrap();
    assert_eq!(
        batch.changes,
        [
            Change::Removed(id("T-1")),
            Change::Kept(stayed),
            Change::Removed(id("T-3")),
            Change::Reset,
        ]
    );
    assert_eq!(batch.cursor, ChangeCursor::of_text("next"));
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
