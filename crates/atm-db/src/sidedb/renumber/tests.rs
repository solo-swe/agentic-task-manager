use atm_common::ProjectRecord;
use serde_json::{Value, json};

use super::{RenumberedKey, renumbered};

fn record(tasks: Value, next: u64) -> ProjectRecord {
    let mut document = json!({"meta": {"key": "DEM", "format": 2, "next_number": next}});
    document["tasks"] = tasks;
    serde_json::from_value(document).unwrap()
}

fn task(n: u8, number: u64) -> Value {
    json!({"id": format!("01a00000-0000-7000-8000-00000000000{n}"), "number": number, "name": format!("t{n}"),
           "type": "feature", "status": "todo"})
}

/// Each task's number and aliases, in the record's order
fn numbers(record: &ProjectRecord) -> Vec<(u64, Value)> {
    record
        .tasks()
        .iter()
        .map(|t| {
            let value = serde_json::to_value(t).unwrap();
            (
                value["number"].as_u64().unwrap(),
                value.get("aliases").cloned().unwrap_or(Value::Null),
            )
        })
        .collect()
}

#[test]
fn no_two_tasks_sharing_a_number_is_nothing_to_do() {
    assert_eq!(renumbered(&record(json!([]), 1)), None);
    assert_eq!(
        renumbered(&record(json!([task(1, 1), task(2, 2)]), 3)),
        None
    );
}

#[test]
fn of_two_tasks_with_one_number_the_later_takes_the_next_free_one_keeping_its_old_key() {
    let (fixed, moves) =
        renumbered(&record(json!([task(1, 1), task(2, 2), task(3, 2)]), 3)).unwrap();
    assert_eq!(
        numbers(&fixed),
        [(1, Value::Null), (2, Value::Null), (3, json!(["DEM-2"]))]
    );
    assert_eq!(
        moves,
        [RenumberedKey {
            from: "DEM-2".into(),
            to: "DEM-3".into()
        }]
    );
    assert_eq!(fixed.next_number(), Some(4));
    assert_eq!(renumbered(&fixed), None, "settled once");
}

#[test]
fn the_next_free_number_is_above_every_number_and_the_stored_next() {
    // The stored next is ahead (a task was deleted): it is the one taken
    let (fixed, _) = renumbered(&record(json!([task(1, 4), task(2, 4)]), 9)).unwrap();
    assert_eq!(numbers(&fixed)[1].0, 9);
    assert_eq!(fixed.next_number(), Some(10));
    // Three on one number and another clash: each later one moves, in turn
    let (fixed, moves) = renumbered(&record(
        json!([task(1, 1), task(2, 1), task(3, 1), task(4, 2), task(5, 2)]),
        3,
    ))
    .unwrap();
    assert_eq!(
        numbers(&fixed).iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        [1, 3, 4, 2, 5]
    );
    assert_eq!(moves.len(), 3);
}

#[test]
fn a_moved_task_keeps_the_aliases_it_had() {
    let mut moving = task(2, 1);
    moving["aliases"] = json!(["T-7"]);
    let (fixed, _) = renumbered(&record(json!([task(1, 1), moving]), 2)).unwrap();
    assert_eq!(numbers(&fixed)[1], (2, json!(["T-7", "DEM-1"])));
}

#[test]
fn a_record_without_task_keys_is_left_as_it_is() {
    let legacy: ProjectRecord = serde_json::from_value(json!({
        "meta": {}, "tasks": [{"id": "T-1", "name": "a"}, {"id": "T-2", "name": "b"}]
    }))
    .unwrap();
    assert_eq!(renumbered(&legacy), None);
}
