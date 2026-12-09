//! A task over its stored object: what it reads of it, and that storing it again changes nothing.

use serde_json::{Value, json};

use super::Task;

fn task(value: Value) -> Task {
    Task::from_value(value).unwrap()
}

#[test]
fn only_an_object_is_a_task() {
    assert_eq!(Task::from_value(json!({})), Some(Task::new()));
    for not_a_task in [json!(null), json!("T-1"), json!(7), json!([{"id": "T-1"}])] {
        assert_eq!(Task::from_value(not_a_task.clone()), None, "{not_a_task}");
    }
}

#[test]
fn a_task_stored_again_is_unchanged_in_its_order_and_its_unknown_fields() {
    let stored = r#"{"status":"todo","id":"T-1","from_a_newer_atm":{"z":1,"a":[2]},"name":"N"}"#;
    let read: Task = serde_json::from_str(stored).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), stored);
    let value: Value = serde_json::from_str(stored).unwrap();
    assert_eq!(read.to_value(), value);
    assert_eq!(Value::from(read.clone()), value);
    assert_eq!(serde_json::to_string(&read.into_value()).unwrap(), stored);
}

#[test]
fn a_fields_text_is_read_and_anything_else_is_absent() {
    let whole = task(json!({"id": "T-1", "name": "N", "status": "todo", "sprint": "S"}));
    assert_eq!(whole.id(), Some("T-1"));
    assert_eq!(whole.name(), Some("N"));
    assert_eq!(whole.status(), Some("todo"));
    assert_eq!(whole.sprint(), Some("S"));
    let odd = task(json!({"id": 7, "name": null, "status": ["todo"], "sprint": {}}));
    let empty = Task::new();
    for task in [odd, empty] {
        assert_eq!(task.id(), None);
        assert_eq!(task.name(), None);
        assert_eq!(task.status(), None);
        assert_eq!(task.sprint(), None);
    }
}

#[test]
fn the_models_rules_set_and_take_out_fields_keeping_the_others_order() {
    let mut task = task(json!({"a": 1, "b": 2, "c": 3}));
    assert_eq!(task.get("a"), Some(&json!(1)));
    assert_eq!(task.get("none"), None);
    assert_eq!(task.insert("b".into(), json!(20)), Some(json!(2)));
    assert_eq!(task.insert("d".into(), json!(4)), None);
    *task.get_mut("a").unwrap() = json!(10);
    *task.entry("e").or_insert(json!(0)) = json!(5);
    let names = |t: &Task| {
        t.stored_fields()
            .map(|(name, _)| name.as_str())
            .collect::<String>()
    };
    assert_eq!(names(&task), "abcde", "a field set again keeps its place");
    assert_eq!(task.shift_remove("b"), Some(json!(20)));
    assert_eq!(names(&task), "acde", "the others keep their order");
    assert_eq!(task.shift_remove("b"), None);
    assert!(!task.is_empty() && Task::new().is_empty());
}

#[test]
fn a_task_is_made_of_its_fields_and_gives_them_back() {
    let fields = json!({"id": "T-1"}).as_object().unwrap().clone();
    let made = Task::from(fields.clone());
    assert_eq!(made.id(), Some("T-1"));
    assert_eq!(serde_json::Map::from(made), fields);
}
