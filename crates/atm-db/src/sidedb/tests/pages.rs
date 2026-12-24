//! ATM-1251: what a page of tasks is ordered and filtered by, indexed by the page lens. Each order sidedb answers is
//! atm-lib's own (`TaskOrder::sort` the oracle); labels and components are found by their elements; the status's ID
//! and kind are derived; the rank the store writes follows the vocabulary.

use std::collections::HashSet;

use atm_common::task_page::TaskOrder;
use sidedb::{Change, CountQuery, Order};

use super::*;

/// Tasks of every kind, with and without a priority, labels, components and each time, one waiting on another
fn page_document() -> Value {
    let task = |n: u8, status: &str, extra: Value| {
        let mut t = json!({
            "id": format!("01a00000-0000-7000-8000-00000000000{n}"),
            "number": n,
            "name": format!("task {n}"),
            "status": status,
            "created_at": format!("2026-12-0{n}T10:00:00Z"),
        });
        if let (Value::Object(t), Value::Object(extra)) = (&mut t, extra) {
            t.extend(extra);
        }
        t
    };
    json!({
        "meta": {
            "id": "abcd1234",
            "key": "ATM",
            "format": 2,
            "next_number": 9,
            "statuses": [
                {"id": "todo", "label": "To do", "kind": "todo"},
                {"id": "in_progress", "label": "In progress", "kind": "active"},
                {"id": "done", "label": "Done", "kind": "done"}
            ]
        },
        "tasks": [
            task(1, "done", json!({"priority": "P1", "labels": ["ui", "api"], "components": ["cli"],
                "started_at": "2026-12-10T09:00:00Z", "completed_at": "2026-12-11T09:00:00Z",
                "updated_at": "2026-12-11T09:00:00Z"})),
            task(2, "todo", json!({"priority": "P3", "labels": ["ui"],
                "updated_at": "2026-12-12T09:00:00Z"})),
            task(3, "todo", json!({"priority": "P0", "components": ["dashboard"],
                "dependencies": ["01a00000-0000-7000-8000-000000000004"]})),
            task(4, "in_progress", json!({"labels": ["api"], "started_at": "2026-12-12T09:00:00Z",
                "updated_at": "2026-12-13T09:00:00Z"})),
            task(5, "todo", json!({"priority": "P0"})),
            task(6, "done", json!({"priority": "P2", "components": ["cli", "dashboard"],
                "started_at": "2026-12-09T09:00:00Z", "completed_at": "2026-12-14T09:00:00Z"})),
            task(7, "todo", json!({})),
            task(8, "in_progress", json!({"priority": "P1", "labels": [],
                "started_at": "2026-12-15T09:00:00Z"}))
        ]
    })
}

/// The numbers of the tasks sidedb lists in `order`
fn listed_in(store: &SidedbStore<InMemoryRepository>, order: TaskOrder) -> Vec<u64> {
    let keys = schema::order_keys(order).expect("an order sidedb answers");
    numbers(store, &Query::kind(schema::TASK).order(Order::by(keys)))
}

fn numbers(store: &SidedbStore<InMemoryRepository>, query: &Query) -> Vec<u64> {
    store
        .db()
        .unwrap()
        .items()
        .list(query)
        .unwrap()
        .entries
        .iter()
        .map(|item| match item.field(schema::NUMBER) {
            Some(sidedb::Value::Scalar(Scalar::Int(n))) => u64::try_from(*n).unwrap(),
            other => panic!("a number, not {other:?}"),
        })
        .collect()
}

/// The numbers of the tasks in `order` as atm-lib sorts them
fn sorted_in(store: &SidedbStore<InMemoryRepository>, order: TaskOrder) -> Vec<u64> {
    let vocab = store.vocabulary().unwrap();
    let ready: HashSet<atm_common::TaskId> =
        store.ready_tasks().unwrap().unwrap().into_iter().collect();
    let mut tasks = store.list_tasks().unwrap();
    order.sort(&mut tasks, vocab, &ready);
    tasks.iter().filter_map(|t| t.number()).collect()
}

fn count(store: &SidedbStore<InMemoryRepository>, query: &Query) -> usize {
    store.db().unwrap().items().count(query).unwrap()
}

#[test]
fn each_order_sidedb_answers_is_atms_own() {
    let store = store_of(&page_document());
    for order in schema::PAGE_ORDERS {
        assert_eq!(
            listed_in(&store, order),
            sorted_in(&store, order),
            "{order:?}"
        );
    }
    assert_eq!(schema::order_keys(TaskOrder::Phase), None, "atm-lib's");
}

#[test]
fn a_page_is_filtered_by_labels_and_components_elements_and_the_statuss_id_and_kind() {
    let store = store_of(&page_document());
    let task = || Query::kind(schema::TASK);
    assert_eq!(numbers(&store, &task().eq("labels", "ui")), [1, 2]);
    assert_eq!(
        numbers(
            &store,
            &task().is_in("labels", [Scalar::from("ui"), Scalar::from("api")])
        ),
        [1, 2, 4]
    );
    // No label: none written, or an empty list
    assert_eq!(numbers(&store, &task().empty("labels")), [3, 5, 6, 7, 8]);
    assert_eq!(
        numbers(&store, &task().eq("components", "dashboard")),
        [3, 6]
    );
    assert_eq!(
        numbers(&store, &task().eq(schema::STATUS_ID, "in_progress")),
        [4, 8]
    );
    assert_eq!(count(&store, &task().eq(schema::STATUS_KIND, "todo")), 4);
    let by_kind = store
        .db()
        .unwrap()
        .items()
        .count_by(&CountQuery::new(task(), schema::STATUS_KIND))
        .unwrap();
    let counted: Vec<(String, u64)> = by_kind
        .entries
        .iter()
        .map(|c| (format!("{:?}", c.value), c.count))
        .collect();
    assert_eq!(
        counted,
        [
            (format!("{:?}", Some(Scalar::from("active"))), 2),
            (format!("{:?}", Some(Scalar::from("done"))), 2),
            (format!("{:?}", Some(Scalar::from("todo"))), 4),
        ]
    );
}

/// The rank is the store's to keep right: a wrong one (written by another atm, or before the vocabulary changed) is
/// written again by the next change, and a reordered vocabulary rewrites the tasks whose rank moved
#[test]
fn the_rank_follows_the_vocabulary_and_a_wrong_one_is_written_again() {
    let mut store = store_of(&page_document());
    let item = store.read().unwrap().tasks.items.item_of(&id(5)).unwrap();
    store
        .db()
        .unwrap()
        .items()
        .update(item, &Change::new().set(schema::RANK, Scalar::Int(99)))
        .unwrap();
    rename(&mut store, 1, "renamed");
    assert_eq!(
        listed_in(&store, TaskOrder::Priority),
        sorted_in(&store, TaskOrder::Priority),
        "task 5's rank written again"
    );
    // P3 first: task 2 (P3) leads, the tasks with none (the default, P2) keep their place
    store
        .change(&mut |work| {
            let mut info = serde_json::to_value(work.record.info()).unwrap();
            info["priorities"] = json!([
                {"id": "P3", "label": "Low"},
                {"id": "P0", "label": "Critical"},
                {"id": "P1", "label": "High"},
                {"id": "P2", "label": "Medium"}
            ]);
            work.record.set_info(serde_json::from_value(info).unwrap());
            Ok(())
        })
        .unwrap();
    let priority = listed_in(&store, TaskOrder::Priority);
    assert_eq!(priority, sorted_in(&store, TaskOrder::Priority));
    assert_eq!(priority[0], 2);
}
