use std::collections::HashSet;

use atm_common::task_page::TaskOrder;
use sidedb::{Change, CountQuery, Order};

use super::*;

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
            ],
            "sprints": [{"id": "S1", "state": "active"}, {"id": "S2", "state": "planned"}]
        },
        "tasks": [
            task(1, "done", json!({"priority": "P1", "labels": ["ui", "api"], "components": ["cli"],
                "started_at": "2026-12-10T09:00:00Z", "completed_at": "2026-12-11T09:00:00Z",
                "updated_at": "2026-12-11T09:00:00Z", "sprint": "S1"})),
            task(2, "todo", json!({"priority": "P3", "labels": ["ui"],
                "updated_at": "2026-12-12T09:00:00Z", "sprint": "S1"})),
            task(3, "todo", json!({"priority": "P0", "components": ["dashboard"],
                "dependencies": ["01a00000-0000-7000-8000-000000000004"]})),
            task(4, "in_progress", json!({"labels": ["api"], "started_at": "2026-12-12T09:00:00Z",
                "updated_at": "2026-12-13T09:00:00Z"})),
            task(5, "todo", json!({"priority": "P0", "related": ["01a00000-0000-7000-8000-000000000001"]})),
            task(6, "done", json!({"priority": "P2", "components": ["cli", "dashboard"],
                "started_at": "2026-12-09T09:00:00Z", "completed_at": "2026-12-14T09:00:00Z",
                "from": ["01a00000-0000-7000-8000-000000000002", "IN-3"]})),
            task(7, "todo", json!({"duplicate_of": "01a00000-0000-7000-8000-000000000001"})),
            task(8, "in_progress", json!({"priority": "P1", "labels": [],
                "started_at": "2026-12-15T09:00:00Z"}))
        ]
    })
}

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
fn the_tasks_holding_a_value_are_read_by_it_alone() {
    use crate::HeldValue;
    let mut document = page_document();
    document["meta"]["releases"] = json!([{"id": "r1", "state": "planned"}]);
    document["tasks"][1]["release"] = json!("r1");
    document["tasks"][4]["release"] = json!("r1");
    document["tasks"][2]["aliases"] = json!(["ATM-12", "T-003"]);
    let store = store_of(&document);
    let holding = |value: HeldValue| -> Vec<u64> {
        store
            .tasks_holding(&value)
            .unwrap()
            .unwrap()
            .iter()
            .filter_map(Task::number)
            .collect()
    };
    let label = |text: &str| HeldValue::Label(atm_common::Label::parse(text).unwrap());
    assert_eq!(
        holding(HeldValue::Release(
            atm_common::ReleaseId::parse("r1").unwrap()
        )),
        [2, 5]
    );
    assert_eq!(holding(label("ui")), [1, 2]);
    assert_eq!(
        holding(HeldValue::Component(
            atm_common::ComponentId::parse("dashboard").unwrap()
        )),
        [3, 6]
    );
    assert_eq!(
        holding(HeldValue::Priority(
            atm_common::PriorityId::parse("P0").unwrap()
        )),
        [3, 5]
    );
    assert_eq!(
        holding(HeldValue::Status(
            atm_common::StatusId::parse("in_progress").unwrap()
        )),
        [4, 8]
    );
    assert_eq!(holding(label("none")), Vec::<u64>::new());
    assert_eq!(
        holding(HeldValue::MadeFrom(atm_common::ItemId::numbered(3))),
        [6]
    );
    assert_eq!(
        holding(HeldValue::MadeFrom(atm_common::ItemId::numbered(4))),
        Vec::<u64>::new()
    );
    let alias = |text: &str| HeldValue::Alias(atm_common::TaskAlias::parse(text).unwrap());
    assert_eq!(holding(alias("ATM-12")), [3]);
    assert_eq!(holding(alias("atm-12")), [3], "in any case");
    assert_eq!(holding(alias("ATM-13")), Vec::<u64>::new());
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

#[test]
fn the_lazy_reads_are_the_snapshots_without_reading_it() {
    let store = store_of(&page_document());
    let settings = store.settings_record().unwrap().unwrap();
    let read = store
        .read_tasks(&[
            id(3),
            id(1),
            atm_common::TaskId::parse("01a00000-0000-7000-8000-00000000000f").unwrap(),
        ])
        .unwrap()
        .unwrap();
    let naming = |n| -> Vec<u64> {
        store
            .tasks_naming(&id(n))
            .unwrap()
            .unwrap()
            .iter()
            .filter_map(Task::number)
            .collect()
    };
    let (named_1, named_4, named_2) = (naming(1), naming(4), naming(2));
    let numbered = |n| -> Vec<u64> {
        store
            .tasks_numbered(n)
            .unwrap()
            .unwrap()
            .iter()
            .filter_map(Task::number)
            .collect()
    };
    let (numbered_3, numbered_none, numbered_huge) =
        (numbered(3), numbered(99), numbered(u64::MAX));
    let page = store
        .task_page(&query(Some(TaskOrder::Key), 0, Some(2)))
        .unwrap()
        .unwrap();
    assert!(store.loaded.get().is_none(), "the snapshot never read");
    assert_eq!(named_1, [5, 7]);
    assert_eq!(named_4, [3]);
    assert_eq!(named_2, [6], "made from it");
    assert_eq!(numbered_3, [3]);
    assert_eq!(numbered_none, Vec::<u64>::new());
    assert_eq!(numbered_huge, Vec::<u64>::new(), "past what sidedb keeps");
    assert_eq!(page.ids, [id(1), id(2)]);
    assert_eq!(settings, store.record().unwrap().with_tasks(Vec::new()));
    let held = |n| store.get_task(&id(n)).unwrap().unwrap().clone();
    assert_eq!(
        read,
        [held(1), held(3)],
        "in the order they were made; one not held left out"
    );
    assert_eq!(store.read_tasks(&[]).unwrap().unwrap(), Vec::<Task>::new());
}

#[test]
fn a_views_lazy_reads_are_its_collections() {
    let mut store = store_of(&page_document());
    store
        .change(&mut |work| {
            let mut item: Task = serde_json::from_value(json!({
                "id": "01a00000-0000-7000-8000-00000000000a",
                "name": "an item",
                "status": "todo",
                "related": ["01a00000-0000-7000-8000-000000000001"]
            }))
            .unwrap();
            item.set_collection(Collection::Inbox);
            work.tasks().push(item);
            Ok(())
        })
        .unwrap();
    let shared = crate::view::SharedStore::new(Box::new(store));
    let item = atm_common::TaskId::parse("01a00000-0000-7000-8000-00000000000a").unwrap();
    let tasks = shared.filtered_view(Collection::Tasks);
    let inbox = shared.filtered_view(Collection::Inbox);
    assert_eq!(
        tasks
            .read_tasks(std::slice::from_ref(&item))
            .unwrap()
            .unwrap(),
        Vec::<Task>::new()
    );
    let read = inbox.read_tasks(&[item.clone(), id(1)]).unwrap().unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].collection(), Collection::Inbox);
    let numbers = |naming: Vec<Task>| {
        naming
            .iter()
            .map(|t| t.id().unwrap().clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        numbers(tasks.tasks_naming(&id(1)).unwrap().unwrap()),
        [id(5), id(7)]
    );
    assert_eq!(
        numbers(inbox.tasks_naming(&id(1)).unwrap().unwrap()),
        [item]
    );
    assert_eq!(
        inbox.settings_record().unwrap().unwrap().info(),
        inbox.record().unwrap().info()
    );
    assert_eq!(
        tasks.settings_record().unwrap().unwrap(),
        tasks.record().unwrap().with_tasks(Vec::new())
    );
}

use crate::page_query::{ElementFilter, SprintFilter, TaskIdPage, TaskPageQuery};
use atm_common::task_page::{ListCount, PageSize, TaskPage};

fn query(order: Option<TaskOrder>, start: u32, size: Option<u32>) -> TaskPageQuery {
    TaskPageQuery {
        page: TaskPage {
            order,
            start: ListCount::new(start),
            size: size.map(|s| PageSize::new(s).unwrap()),
        },
        ..TaskPageQuery::of(Collection::Tasks)
    }
}

fn answered(
    store: &SidedbStore<InMemoryRepository>,
    q: &TaskPageQuery,
) -> Option<(Vec<u64>, u32, [usize; 3], u32)> {
    let page: TaskIdPage = store.task_page(q)?.unwrap();
    let numbers = page
        .ids
        .iter()
        .map(|id| store.get_task(id).unwrap().unwrap().number().unwrap())
        .collect();
    Some((
        numbers,
        page.total.get(),
        [Kind::Todo, Kind::Active, Kind::Done].map(|k| page.kinds.of(k)),
        page.without_kind.get(),
    ))
}

fn label(text: &str) -> atm_common::Label {
    atm_common::Label::parse(text).unwrap()
}

#[test]
fn a_page_is_ordered_cut_and_counted_by_sidedb() {
    let store = store_of(&page_document());
    assert_eq!(
        answered(&store, &query(Some(TaskOrder::Key), 0, Some(3))),
        Some((vec![1, 2, 3], 8, [4, 2, 2], 0))
    );
    assert_eq!(
        answered(&store, &query(Some(TaskOrder::Priority), 3, Some(3))).map(|a| a.0),
        Some(vec![8, 4, 6])
    );
    assert_eq!(
        answered(&store, &query(Some(TaskOrder::Key), 20, Some(3))),
        Some((vec![], 8, [4, 2, 2], 0))
    );
    assert_eq!(
        answered(&store, &query(None, 0, Some(0))).map(|a| (a.0, a.1)),
        Some((vec![], 8))
    );
    assert_eq!(
        answered(&store, &query(None, 0, None)).map(|a| a.0),
        Some((1..=8).collect())
    );
}

#[test]
fn a_pages_filters_are_atm_libs() {
    let store = store_of(&page_document());
    let with = |f: &dyn Fn(&mut TaskPageQuery)| {
        let mut q = query(Some(TaskOrder::Key), 0, None);
        f(&mut q);
        answered(&store, &q).map(|a| a.0)
    };
    assert_eq!(
        with(&|q| q.labels = ElementFilter {
            values: vec![label("ui")],
            none: true
        }),
        Some(vec![1, 2, 3, 5, 6, 7, 8])
    );
    assert_eq!(
        with(&|q| q.components = ElementFilter {
            values: vec![atm_common::ComponentId::parse("dashboard").unwrap()],
            none: false
        }),
        Some(vec![3, 6])
    );
    assert_eq!(
        with(&|q| q.priorities = vec![atm_common::PriorityId::parse("P2").unwrap()]),
        Some(vec![4, 6, 7])
    );
    assert_eq!(
        with(&|q| q.priorities = vec![atm_common::PriorityId::parse("P9").unwrap()]),
        Some(vec![]),
        "no task's effective priority"
    );
    assert_eq!(
        with(&|q| q.statuses = vec![atm_common::StatusId::parse("in_progress").unwrap()]),
        Some(vec![4, 8])
    );
    assert_eq!(
        with(&|q| q.sprints = Some(SprintFilter {
            sprints: vec![atm_common::SprintId::parse("S1").unwrap()],
            backlog: false
        })),
        Some(vec![1, 2])
    );
    assert_eq!(
        with(&|q| q.sprints = Some(SprintFilter {
            sprints: vec![],
            backlog: true
        })),
        Some(vec![3, 4, 5, 6, 7, 8])
    );
    assert_eq!(
        with(&|q| {
            q.ready = true;
            q.page.order = Some(TaskOrder::ReadyFirst);
        }),
        Some(vec![5, 7, 2])
    );
    assert_eq!(with(&|q| q.blocked = true), Some(vec![3]));
    assert_eq!(
        with(&|q| q.only = Some(vec![id(2), id(6)])),
        Some(vec![2, 6])
    );
    let inbox = TaskPageQuery {
        collection: Collection::Inbox,
        ..query(None, 0, None)
    };
    assert_eq!(answered(&store, &inbox).map(|a| a.1), Some(0));
}

#[test]
fn a_page_sidedb_cant_answer_exactly_is_none() {
    let mut store = store_of(&page_document());
    assert!(answered(&store, &query(Some(TaskOrder::Phase), 0, None)).is_none());
    let sprint = |backlog| {
        let mut q = query(None, 0, None);
        q.sprints = Some(SprintFilter {
            sprints: vec![],
            backlog,
        });
        q
    };
    let ready = || {
        let mut q = query(None, 0, None);
        q.ready = true;
        q
    };
    let ranked = || query(Some(TaskOrder::Priority), 0, None);
    assert!(answered(&store, &sprint(true)).is_some());
    assert!(answered(&store, &ready()).is_some());
    store
        .change(&mut |work| {
            let task = work
                .tasks()
                .iter_mut()
                .find(|t| t.id() == Some(&id(7)))
                .unwrap();
            let mut value = serde_json::to_value(&*task).unwrap();
            value["sprint"] = json!("s1");
            value["dependencies"] = json!(["abcd9999:01a00000-0000-7000-8000-000000000009"]);
            *task = serde_json::from_value(value).unwrap();
            Ok(())
        })
        .unwrap();
    assert!(answered(&store, &sprint(true)).is_none());
    assert!(answered(&store, &ready()).is_none());
    assert!(answered(&store, &query(Some(TaskOrder::ReadyFirst), 0, None)).is_none());
    assert!(
        answered(&store, &query(Some(TaskOrder::Key), 0, None)).is_some(),
        "the rest is answered"
    );
    assert!(answered(&store, &ranked()).is_some());
    let item = store.read().unwrap().tasks.items.item_of(&id(5)).unwrap();
    store
        .db()
        .unwrap()
        .items()
        .update(item, &Change::new().set(schema::RANK, Scalar::Null))
        .unwrap();
    let store = SidedbStore::of(store.repo, store.database, None);
    assert!(answered(&store, &ranked()).is_none());
}
