use atm_common::{Collection, Task, TaskId};
use serde_json::{Value, json};

use super::*;
use crate::memory::{MemoryStore, SharedMemoryStore};
use crate::task_store::TaskStore;

fn task(value: Value) -> Task {
    serde_json::from_value(value).expect("a task")
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn store(working: Vec<Task>, archive: Vec<Task>) -> TaskStore {
    let meta = json!({"key": "ATM", "releases": [{"id": "1.0"}]});
    SharedMemoryStore::new(MemoryStore::new(working, archive, meta.as_object().unwrap()).unwrap())
        .open()
}

fn held() -> TaskStore {
    let mut item = task(json!({"id": "I-1", "number": 9, "status": "created"}));
    item.set_collection(Collection::Inbox);
    store(
        vec![
            task(
                json!({"id": "T-1", "number": 1, "status": "done", "release": "1.0",
                "labels": ["ui"], "aliases": ["OLD-7"]}),
            ),
            task(
                json!({"id": "T-2", "number": 2, "status": "todo", "dependencies": ["T-1"],
                "priority": "P1", "type": "bug", "components": ["app"]}),
            ),
            task(
                json!({"id": "T-3", "number": 3, "status": "todo", "related": ["T-1"],
                "dependencies": ["T-1"]}),
            ),
            task(
                json!({"id": "T-4", "number": 4, "status": "todo", "duplicate_of": "T-2",
                "from": ["T-1", "IN-1"]}),
            ),
            task(json!({"id": "T-5", "status": "todo"})),
            item,
        ],
        vec![
            task(json!({"id": "T-0", "number": 7, "status": "done", "name": "first"})),
            task(json!({"id": "T-0", "number": 7, "status": "done", "name": "again"})),
        ],
    )
}

const NONE: [&str; 0] = [];

fn ids(tasks: &[Task]) -> Vec<&str> {
    tasks
        .iter()
        .filter_map(|t| t.id().map(TaskId::as_str))
        .collect()
}

#[test]
fn a_search_keeps_the_tasks_matching_its_text_and_the_querys_other_conditions() {
    use atm_common::search::SearchText;
    use atm_common::task_page::ListCount;

    let tasks = store(
        vec![
            task(json!({"id": "T-1", "name": "parser crash", "priority": "P1"})),
            task(json!({"id": "T-2", "name": "lexer crash"})),
            task(json!({"id": "T-3", "name": "docs"})),
        ],
        vec![task(json!({"id": "T-0", "name": "old crash"}))],
    );
    let dao = tasks.task_dao().unwrap();
    let crash = Query::new().matching(SearchText::parse("crash").unwrap());
    assert_eq!(
        ids(&every(&dao, &crash).unwrap()),
        ["T-1", "T-2"],
        "working only"
    );
    let p1 = crash
        .clone()
        .eq(Field::named("priority"), FieldValue::Text("P1".into()));
    assert_eq!(ids(&every(&dao, &p1).unwrap()), ["T-1"]);
    assert_eq!(
        dao.count(&crash, None).unwrap().total(),
        ListCount::of_len(2)
    );
    let ordered = crash
        .clone()
        .order_by(NUMBER, crate::record_query::Direction::Ascending);
    assert!(dao.list(&ordered, None).is_err(), "best match first");
    let one = atm_common::task_page::PageSize::new(1).unwrap();
    let next = dao.list(&Query::new().limit(one), None).unwrap().next;
    assert!(dao.list(&crash, next.as_ref()).is_err(), "one page");
    assert!(
        tasks.sprint_dao().unwrap().list(&crash, None).is_err(),
        "only tasks are searched"
    );
}

#[test]
fn the_tasks_with_ids_are_those_held_each_once() {
    let store = held();
    let dao = store.task_dao().unwrap();
    let found = tasks_with_ids(&dao, &[tid("T-3"), tid("T-9"), tid("T-1"), tid("T-3")]).unwrap();
    assert_eq!(
        ids(&found),
        ["T-1", "T-3"],
        "the store's order; one not held left out"
    );
    assert_eq!(tasks_with_ids(&dao, &[]).unwrap(), Vec::<Task>::new());
    assert!(
        tasks_with_ids(&dao, &[tid("T-0")]).unwrap().is_empty(),
        "an archived task isn't a working one"
    );
}

#[test]
fn ids_past_one_querys_worth_are_read_in_batches() {
    let many: Vec<Task> = (1..=IDS_PER_QUERY + 2)
        .map(|n| task(json!({"id": format!("T-{n}"), "number": n})))
        .collect();
    let store = store(many, Vec::new());
    let asked: Vec<TaskId> = (1..=IDS_PER_QUERY + 2)
        .rev()
        .map(|n| tid(&format!("T-{n}")))
        .collect();
    let found = tasks_with_ids(&store.task_dao().unwrap(), &asked).unwrap();
    assert_eq!(found.len(), IDS_PER_QUERY + 2);
}

#[test]
fn the_tasks_naming_one_are_its_dependents_relatives_duplicates_and_those_made_from_it() {
    let store = held();
    let dao = store.task_dao().unwrap();
    assert_eq!(
        ids(&tasks_naming(&dao, &[tid("T-1")]).unwrap()),
        ["T-2", "T-3", "T-4"],
        "a dependency, a related task and a source; T-3 once"
    );
    assert_eq!(ids(&tasks_naming(&dao, &[tid("T-2")]).unwrap()), ["T-4"]);
    assert_eq!(ids(&tasks_naming(&dao, &[tid("T-5")]).unwrap()), NONE);
    assert_eq!(
        ids(&tasks_naming(&dao, &[tid("I-1")]).unwrap()),
        NONE,
        "an inbox item a task was made from is no task it names"
    );
}

#[test]
fn a_number_finds_its_tasks_and_one_past_what_a_store_counts_none() {
    let store = held();
    let dao = store.task_dao().unwrap();
    assert_eq!(ids(&tasks_numbered(&dao, 2).unwrap()), ["T-2"]);
    assert_eq!(ids(&tasks_numbered(&dao, 99).unwrap()), NONE);
    assert_eq!(ids(&tasks_numbered(&dao, u64::MAX).unwrap()), NONE);
}

#[test]
fn each_held_value_finds_the_tasks_holding_it_as_their_own() {
    let store = held();
    let dao = store.task_dao().unwrap();
    let holding = |value: HeldValue| {
        tasks_holding(&dao, &value)
            .unwrap()
            .iter()
            .filter_map(|t| t.id().map(ToString::to_string))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        holding(HeldValue::Release(
            atm_common::ReleaseId::parse("1.0").unwrap()
        )),
        ["T-1"]
    );
    assert_eq!(
        holding(HeldValue::Label(atm_common::Label::parse("ui").unwrap())),
        ["T-1"]
    );
    assert_eq!(
        holding(HeldValue::Component(
            atm_common::ComponentId::parse("app").unwrap()
        )),
        ["T-2"]
    );
    assert_eq!(
        holding(HeldValue::Status(
            atm_common::StatusId::parse("done").unwrap()
        )),
        ["T-1"]
    );
    assert_eq!(
        holding(HeldValue::Type(atm_common::TypeId::parse("bug").unwrap())),
        ["T-2"]
    );
    assert_eq!(
        holding(HeldValue::Priority(
            atm_common::PriorityId::parse("P1").unwrap()
        )),
        ["T-2"]
    );
    assert_eq!(
        holding(HeldValue::MadeFrom(atm_common::ItemId::numbered(1))),
        ["T-4"]
    );
    assert_eq!(
        holding(HeldValue::Alias(
            atm_common::TaskAlias::parse("old-7").unwrap()
        )),
        ["T-1"],
        "in any case"
    );
}

#[test]
fn the_highest_number_is_each_collections_own() {
    let store = held();
    let dao = store.task_dao().unwrap();
    let highest = |collection| {
        highest_numbered(&dao, collection)
            .unwrap()
            .and_then(|t| t.number())
    };
    assert_eq!(highest(Collection::Tasks), Some(4), "T-5 has no number");
    assert_eq!(highest(Collection::Inbox), Some(9));
    let unnumbered = store_of_unnumbered();
    assert_eq!(
        highest_numbered(&unnumbered.task_dao().unwrap(), Collection::Tasks).unwrap(),
        None
    );
}

fn store_of_unnumbered() -> TaskStore {
    store(vec![task(json!({"id": "T-1"}))], Vec::new())
}

#[test]
fn the_archive_is_read_in_its_order_and_a_task_in_it_twice_by_its_latest() {
    let store = held();
    let dao = store.task_dao().unwrap();
    let archived_names: Vec<&str> = archived(&dao)
        .unwrap()
        .iter()
        .filter_map(Task::name)
        .map(|name| match name {
            "first" => "first",
            _ => "again",
        })
        .collect();
    assert_eq!(archived_names, ["first", "again"]);
    assert_eq!(
        archived_task(&dao, &tid("T-0"))
            .unwrap()
            .and_then(|t| t.name().map(ToString::to_string)),
        Some("again".to_owned())
    );
    assert!(archived_task(&dao, &tid("T-1")).unwrap().is_none());
}
