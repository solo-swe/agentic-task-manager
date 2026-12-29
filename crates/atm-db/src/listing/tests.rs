use atm_common::task_page::{ListCount, PageSize};
use atm_common::{Collection, Task};
use serde_json::{Value, json};

use super::{HeldTasks, count_of, page_of, task_value};
use crate::record_query::{Direction, Field, FieldValue, Query, READY, READY_UNSURE};

fn task(stored: Value) -> Task {
    serde_json::from_value(stored).expect("a task")
}

fn held() -> Vec<Task> {
    let mut item = task(json!({"id": "I-1", "priority": "P1"}));
    item.set_collection(Collection::Inbox);
    vec![
        task(json!({"id": "T-1", "priority": "P2", "labels": ["ux", "api"], "number": 3})),
        task(json!({"id": "T-2", "priority": "P1", "number": 1})),
        item,
        task(json!({"id": "T-3", "labels": [], "number": 2})),
    ]
}

fn text(value: &str) -> FieldValue {
    FieldValue::Text(value.into())
}

fn ids(query: &Query) -> Vec<String> {
    ids_after(query, None).0
}

fn ids_after(query: &Query, after: Option<&ListCount>) -> (Vec<String>, Option<ListCount>) {
    let tasks = held();
    let page = page_of(&tasks, task_value, query, after).unwrap();
    let listed = page
        .entries
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    (listed, page.next)
}

#[test]
fn a_query_of_the_collection_status_and_id_alone_keeps_what_the_whole_value_keeps() {
    let mut tasks = held();
    tasks.push(task(json!({"id": "T-4", "status": "done"})));
    tasks.push(task(json!({"status": "todo"})));
    let vocabulary = atm_common::Vocabulary::default();
    let derived = HeldTasks::of(&tasks, &vocabulary);
    let collection = Field::named("collection");
    let status = Field::named("status");
    let id = Field::named("id");
    for (query, by) in [
        (Query::new(), None),
        (
            Query::new().one_of_or_empty(collection, vec![text("tasks")]),
            None,
        ),
        (Query::new().eq(collection, text("inbox")), None),
        (
            Query::new().one_of(status, vec![text("done"), text("todo")]),
            None,
        ),
        (Query::new().empty(status), None),
        (
            Query::new().one_of(id, vec![text("T-4"), text("I-1")]),
            None,
        ),
        (Query::new().eq(status, text("todo")), Some(collection)),
        (
            Query::new()
                .eq(id, text("T-1"))
                .order_by(Field::named("number"), Direction::Ascending),
            None,
        ),
    ] {
        let page = |value: &dyn Fn(&Task) -> Value| {
            page_of(&tasks, value, &query, None)
                .unwrap()
                .entries
                .iter()
                .map(|t| t.id().map(ToString::to_string))
                .collect::<Vec<_>>()
        };
        let whole = page(&|t: &Task| derived.value(t));
        assert_eq!(
            page(&super::task_value_for(&query, by, &derived)),
            whole,
            "{query:?}"
        );
        assert_eq!(
            count_of(
                &tasks,
                super::task_value_for(&query, by, &derived),
                &query,
                by
            )
            .unwrap(),
            count_of(&tasks, |t: &Task| derived.value(t), &query, by).unwrap(),
            "{query:?} by {by:?}"
        );
    }
}

#[test]
fn each_condition_keeps_the_records_it_passes() {
    let priority = Field::named("priority");
    let labels = Field::named("labels");
    let collection = Field::named("collection");
    for (query, kept) in [
        (Query::new(), vec!["T-1", "T-2", "I-1", "T-3"]),
        (Query::new().eq(priority, text("P1")), vec!["T-2", "I-1"]),
        (
            Query::new().one_of(priority, vec![text("P2"), text("P9")]),
            vec!["T-1"],
        ),
        (Query::new().empty(priority), vec!["T-3"]),
        (Query::new().eq(labels, text("api")), vec!["T-1"]),
        (Query::new().empty(labels), vec!["T-2", "I-1", "T-3"]),
        (
            Query::new().eq(collection, text("tasks")),
            vec!["T-1", "T-2", "T-3"],
        ),
        (Query::new().eq(collection, text("inbox")), vec!["I-1"]),
        (
            Query::new()
                .eq(priority, text("P1"))
                .eq(collection, text("tasks")),
            vec!["T-2"],
        ),
        (
            Query::new().eq(Field::named("number"), FieldValue::Number(2)),
            vec!["T-3"],
        ),
        (Query::new().eq(priority, FieldValue::Number(1)), vec![]),
    ] {
        assert_eq!(ids(&query), kept, "{query:?}");
        let limited = query.clone().limit(PageSize::new(1).unwrap());
        assert_eq!(
            count_of(&held(), task_value, &limited, None)
                .unwrap()
                .total(),
            ListCount::of_len(kept.len()),
            "{query:?}: counted whatever the limit"
        );
    }
}

#[test]
fn one_of_or_empty_keeps_a_value_given_or_nothing_held() {
    let priority = Field::named("priority");
    let labels = Field::named("labels");
    assert_eq!(
        ids(&Query::new().one_of_or_empty(priority, vec![text("P2")])),
        ["T-1", "T-3"]
    );
    assert_eq!(
        ids(&Query::new().one_of_or_empty(labels, vec![text("api")])),
        ["T-1", "T-2", "I-1", "T-3"],
        "T-2 and I-1 hold none, T-3 an empty list"
    );
    assert_eq!(
        ids(&Query::new().one_of_or_empty(priority, Vec::new())),
        ["T-3"],
        "no values: those holding nothing"
    );
}

#[test]
fn a_count_by_a_field_counts_each_value_and_each_element_of_a_list() {
    let priority = Field::named("priority");
    let by_priority = count_of(&held(), task_value, &Query::new(), Some(priority)).unwrap();
    assert_eq!(by_priority.total(), ListCount::of_len(4));
    assert_eq!(by_priority.of(&text("P1")), ListCount::of_len(2));
    assert_eq!(by_priority.of(&text("P2")), ListCount::of_len(1));
    assert_eq!(by_priority.of(&text("P3")), ListCount::default());
    let by_label = count_of(
        &held(),
        task_value,
        &Query::new(),
        Some(Field::named("labels")),
    )
    .unwrap();
    let labels: Vec<_> = by_label.values().cloned().collect();
    assert_eq!(
        labels,
        [
            (text("ux"), ListCount::of_len(1)),
            (text("api"), ListCount::of_len(1))
        ]
    );
    let by_number = count_of(
        &held(),
        task_value,
        &Query::new().eq(priority, text("P1")),
        Some(Field::named("number")),
    )
    .unwrap();
    assert_eq!(by_number.total(), ListCount::of_len(2));
    assert_eq!(
        by_number.values().cloned().collect::<Vec<_>>(),
        [(FieldValue::Number(1), ListCount::of_len(1))],
        "I-1 has none: in the total only"
    );
    let plain = count_of(&held(), task_value, &Query::new(), None).unwrap();
    assert_eq!(plain.values().count(), 0);
}

#[test]
fn a_query_with_a_text_is_refused_by_the_listing_of_other_records() {
    let text = atm_common::search::SearchText::parse("api").unwrap();
    let query = Query::new().matching(text);
    let listed = page_of(&held(), task_value, &query, None).unwrap_err();
    assert!(listed.to_string().contains("only tasks"), "{listed}");
    assert!(count_of(&held(), task_value, &query, None).is_err());
}

#[test]
fn the_order_runs_by_each_key_in_turn_a_missing_field_last() {
    let priority = Field::named("priority");
    let number = Field::named("number");
    assert_eq!(
        ids(&Query::new().order_by(number, Direction::Ascending)),
        ["T-2", "T-3", "T-1", "I-1"]
    );
    assert_eq!(
        ids(&Query::new().order_by(number, Direction::Descending)),
        ["T-1", "T-3", "T-2", "I-1"]
    );
    assert_eq!(
        ids(&Query::new()
            .order_by(priority, Direction::Ascending)
            .order_by(number, Direction::Descending)),
        ["T-2", "I-1", "T-1", "T-3"],
        "I-1 has no number: last of the P1s"
    );
}

#[test]
fn a_limit_makes_pages_each_starting_where_the_last_ended() {
    let two = Query::new().limit(PageSize::new(2).unwrap());
    let (first, next) = ids_after(&two, None);
    assert_eq!(first, ["T-1", "T-2"]);
    let next = next.expect("more");
    let (second, after) = ids_after(&two, Some(&next));
    assert_eq!(second, ["I-1", "T-3"]);
    assert_eq!(after, None, "the last page");
    let (past, none) = ids_after(&two, Some(&ListCount::of_len(9)));
    assert_eq!((past, none), (Vec::<String>::new(), None));
}

#[test]
fn a_held_tasks_readiness_is_what_the_store_can_tell_and_the_rest_unsure() {
    let tasks: Vec<Task> = [
        json!({"id": "T-1", "status": "done"}),
        json!({"id": "T-2", "status": "todo"}),
        json!({"id": "T-3", "status": "todo", "dependencies": ["T-1"]}),
        json!({"id": "T-4", "status": "todo", "dependencies": ["T-2"]}),
        json!({"id": "T-5", "status": "todo", "dependencies": ["T-1", "T-9"]}),
        json!({"id": "T-6", "status": "todo", "dependencies": ["01a00000-0000-7000-8000-000000000001:01a00000-0000-7000-8000-000000000002"]}),
        json!({"id": "T-7", "status": "skipped"}),
        json!({"id": "T-8", "status": "todo", "dependencies": ["T-7"]}),
        json!({"id": "T-10", "status": "in_progress", "dependencies": ["T-9"]}),
        json!({"id": "T-11", "status": "todo", "dependencies": ["T-12"]}),
        json!({"id": "T-12"}),
    ]
    .into_iter()
    .map(task)
    .collect();
    let vocabulary = atm_common::Vocabulary::default();
    let held = HeldTasks::of(&tasks, &vocabulary);
    let flagged = |field: Field| -> Vec<String> {
        tasks
            .iter()
            .filter(|t| held.value(t)[field.name()] == json!(true))
            .filter_map(|t| t.id().map(ToString::to_string))
            .collect()
    };
    assert_eq!(
        flagged(READY),
        ["T-2", "T-3", "T-5", "T-6"],
        "T-4 waits on T-2; T-8's dependency is skipped; T-11's has no status; T-10 isn't to do"
    );
    assert_eq!(
        flagged(READY_UNSURE),
        ["T-5", "T-6", "T-8"],
        "one not held, another project's, a skipped one"
    );
}
