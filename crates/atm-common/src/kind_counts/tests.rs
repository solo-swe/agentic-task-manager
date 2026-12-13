//! Tasks counted by kind: none, one, many; each kind in its place; served without the kinds no task has.

use serde_json::json;

use super::KindCounts;
use crate::Kind;

#[test]
fn no_tasks_count_nothing_and_are_served_as_an_empty_map() {
    let none = KindCounts::default();
    assert_eq!(none.total(), 0);
    assert_eq!(none.present().count(), 0);
    assert_eq!(serde_json::to_value(none).unwrap(), json!({}));
}

#[test]
fn each_kind_is_counted_in_its_own_place() {
    for kind in Kind::ALL {
        let one: KindCounts = [kind].into_iter().collect();
        assert_eq!(one.of(kind), 1, "{kind:?}");
        assert_eq!(one.total(), 1);
        for other in Kind::ALL.into_iter().filter(|k| *k != kind) {
            assert_eq!(one.of(other), 0, "{kind:?} counted as {other:?}");
        }
        assert_eq!(
            serde_json::to_value(one).unwrap(),
            json!({kind.as_str(): 1})
        );
    }
}

#[test]
fn many_tasks_are_served_in_the_kinds_order_whatever_order_they_came_in() {
    let counts: KindCounts = [
        Kind::Done,
        Kind::Todo,
        Kind::Done,
        Kind::Skipped,
        Kind::Done,
    ]
    .into_iter()
    .collect();
    assert_eq!(counts.total(), 5);
    assert_eq!(
        counts.present().collect::<Vec<_>>(),
        [(Kind::Todo, 1), (Kind::Done, 3), (Kind::Skipped, 1)]
    );
    assert_eq!(
        serde_json::to_string(&counts).unwrap(),
        r#"{"todo":1,"done":3,"skipped":1}"#
    );
}

#[test]
fn adding_one_counts_like_collecting() {
    let mut counts = KindCounts::default();
    counts.add(Kind::Review);
    counts.add(Kind::Review);
    assert_eq!(counts, [Kind::Review, Kind::Review].into_iter().collect());
}
