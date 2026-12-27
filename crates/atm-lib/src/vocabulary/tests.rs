use super::served;
use atm_common::ProjectRecord;
use atm_common::vocabulary::Vocabulary;
use serde_json::{Value, json};

fn record(meta: Value) -> ProjectRecord {
    assert!(meta.is_object(), "a meta object");
    let mut record = serde_json::Map::new();
    record.insert("meta".into(), meta);
    serde_json::from_value(Value::Object(record)).unwrap()
}

fn serve(meta: Value) -> Value {
    let record = record(meta);
    let phases: Vec<_> = record.phases().cloned().collect();
    json!(served(
        &Vocabulary::of_record(&record).unwrap(),
        record.info(),
        &phases
    ))
}

#[test]
fn the_vocabulary_is_served_in_its_order() {
    let v = serve(json!({}));
    let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "statuses",
            "types",
            "priorities",
            "default_priority",
            "labels",
            "components",
            "workflow",
            "review",
            "phases"
        ]
    );
}

#[test]
fn without_a_vocabulary_the_defaults_are_served() {
    let v = serve(json!({}));
    let kinds: Vec<&str> = v["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["todo", "active", "review", "blocked", "done", "skipped"]
    );
    assert_eq!(
        v["statuses"][0],
        json!({"id": "todo", "label": "To Do", "kind": "todo"})
    );
    assert_eq!(v["priorities"][0]["id"], json!("P0"));
    assert_eq!(v["default_priority"], json!("P2"));
    assert_eq!(v["types"][0]["id"], json!("feature"));
    assert_eq!(v["labels"], json!([]));
    assert_eq!(v["components"], json!([]));
    assert_eq!(v["workflow"], Value::Null);
    assert!(v["review"].is_string());
    assert_eq!(v["phases"], json!([]));
}

#[test]
fn named_phases_are_served_others_left_out() {
    let v = serve(json!({"phases": [
        {"id": 1, "name": "Foundations"}, {"id": 2}, {"id": "x", "name": "not a number"}, {"id": 3, "name": ""}
    ]}));
    assert_eq!(v["phases"], json!([{"id": 1, "name": "Foundations"}]));
}

#[test]
fn a_projects_own_lists_are_served_as_atm_resolves_them() {
    let v = serve(json!({
        "statuses": [
            {"id": "open", "label": "Open", "kind": "todo"},
            {"id": "doing", "kind": "active"},
            {"id": "shipped", "label": "Shipped", "kind": "done"}
        ],
        "priorities": [{"id": "must"}, {"id": "should"}, {"id": "could"}],
        "default_priority": "could"
    }));
    assert_eq!(v["statuses"][1]["id"], json!("doing"));
    assert_eq!(v["statuses"][1]["kind"], json!("active"));
    assert_eq!(
        v["statuses"][2],
        json!({"id": "shipped", "label": "Shipped", "kind": "done"})
    );
    let priorities: Vec<&str> = v["priorities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(priorities, ["must", "should", "could"]);
    assert_eq!(v["default_priority"], json!("could"));
    let middle = serve(json!({"priorities": [{"id": "a"}, {"id": "b"}, {"id": "c"}]}));
    assert_eq!(middle["default_priority"], json!("b"));
}

#[test]
fn labels_are_ids_or_entries_with_their_text_in_meta_order() {
    let v = serve(json!({"labels": [
        "ux",
        {"id": "api", "label": "API"},
        {"id": "docs"},
        {"label": "no id"},
        ""
    ]}));
    assert_eq!(
        v["labels"],
        json!([
            {"id": "ux", "label": "ux"},
            {"id": "api", "label": "API"},
            {"id": "docs", "label": "docs"}
        ])
    );
}

#[test]
fn components_keep_their_order_paths_and_review_with_a_label() {
    let v = serve(json!({"components": [
        {"id": "dash", "label": "Dashboard", "paths": ["dashboard/**"], "review": "async"},
        {"id": "cli", "paths": ["crates/**"]}
    ]}));
    assert_eq!(
        v["components"],
        json!([
            {"id": "dash", "label": "Dashboard", "paths": ["dashboard/**"], "review": "async"},
            {"id": "cli", "label": "cli", "paths": ["crates/**"]}
        ])
    );
}

#[test]
fn the_workflow_has_its_defaults_filled_in() {
    let v = serve(json!({"workflow": {"type": "pull-request", "base": "main"}}));
    assert_eq!(v["workflow"]["type"], json!("pull-request"));
    assert_eq!(v["workflow"]["base"], json!("main"));
    assert_eq!(v["workflow"]["max_rounds"], json!(3));
    assert_eq!(v["workflow"]["verify"], json!(true));
    assert_eq!(
        serde_json::to_string(&v["workflow"]).unwrap(),
        r#"{"type":"pull-request","base":"main","verify":true,"max_rounds":3,"commit_template":"feat({id}): {name}"}"#,
        "in the workflow's order"
    );
}

#[test]
fn a_broken_list_is_served_as_its_default_by_a_tolerant_read() {
    let record =
        record(json!({"statuses": [{"id": "x", "kind": "nonsense"}], "types": [{"id": "chore"}]}));
    let (vocab, problems, usable) = Vocabulary::tolerant(&record);
    assert_eq!(problems.len(), 1, "{problems:?}");
    let v = json!(served(&vocab, usable.info(), &[]));
    assert_eq!(v["statuses"][0]["id"], json!("todo"));
    assert_eq!(v["types"], json!([{"id": "chore", "label": "Chore"}]));
}
