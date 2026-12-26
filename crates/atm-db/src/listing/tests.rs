use atm_common::task_page::{ListCount, PageSize};
use atm_common::{Collection, Task};
use serde_json::{Value, json};

use super::{count_of, page_of, task_value};
use crate::record_query::{Direction, Field, FieldValue, Query};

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
    let page = page_of(&tasks, task_value, query, after);
    let listed = page
        .entries
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    (listed, page.next)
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
            count_of(&held(), task_value, &limited),
            ListCount::of_len(kept.len()),
            "{query:?}: counted whatever the limit"
        );
    }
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
