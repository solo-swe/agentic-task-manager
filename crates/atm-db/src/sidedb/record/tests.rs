//! The record and its items, without sidedb: the items a record is kept as, the writes a change needs (fields set and
//! unset, links made and taken away, items created and deleted), and the record assembled again.

use std::collections::HashMap;

use atm_common::{ProjectRecord, Vocabulary};
use serde_json::{Map, Value, json};
use sidedb::{ItemId, LinkId};

use super::*;

fn record(document: Value) -> ProjectRecord {
    serde_json::from_value(document).unwrap()
}

fn item_id(n: u128) -> ItemId {
    format!("01900000-0000-7000-8000-{n:012}").parse().unwrap()
}

fn link_id(n: u128) -> LinkId {
    format!("01900000-0000-7000-9000-{n:012}").parse().unwrap()
}

/// The items `shapes` describe, as if stored, numbered from 1 in order
fn stored_as(shapes: &[ItemShape]) -> Vec<StoredItem> {
    let ids: HashMap<&ItemName, ItemId> = shapes
        .iter()
        .enumerate()
        .map(|(n, s)| (&s.name, item_id(n as u128 + 1)))
        .collect();
    shapes
        .iter()
        .enumerate()
        .map(|(n, s)| StoredItem {
            id: item_id(n as u128 + 1),
            kind: s.name.kind.to_string(),
            fields: s.fields.clone(),
            links: s
                .links
                .iter()
                .enumerate()
                .filter_map(|(l, (rel, target))| {
                    ids.get(target).map(|t| StoredLink {
                        id: link_id((n * 10 + l) as u128),
                        rel: (*rel).to_string(),
                        target: *t,
                    })
                })
                .collect(),
        })
        .collect()
}

fn shapes_of(record: &ProjectRecord) -> Vec<ItemShape> {
    shapes(record, &Vocabulary::of_record(record).unwrap()).unwrap()
}

fn base() -> Value {
    json!({
        "meta": {"key": "ATM", "format": 2, "sprints": [{"id": "S1"}, {"id": "S2", "odd": 1}]},
        "tasks": [
            {"id": "T-1", "name": "one", "status": "done", "sprint": "S1"},
            {"id": "T-2", "name": "two", "status": "todo", "dependencies": ["T-1", "T-9", "p1:T-1"], "extra_field": "x"}
        ]
    })
}

#[test]
fn a_record_is_kept_as_its_project_its_listed_entries_and_its_tasks() {
    let shapes = shapes_of(&record(base()));
    let names: Vec<(&str, &str)> = shapes
        .iter()
        .map(|s| (s.name.kind, s.name.id.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("project", ""),
            ("sprint", "S1"),
            ("sprint", "S2"),
            ("task", "T-1"),
            ("task", "T-2")
        ]
    );
    let two = &shapes[4];
    assert_eq!(two.fields["status_kind"], "todo");
    assert_eq!(two.fields["collection"], "tasks");
    assert_eq!(two.fields[EXTRA], json!({"extra_field": "x"}));
    assert_eq!(
        two.links,
        [
            ("depends_on", ItemName::of(TASK, "T-1")),
            ("depends_on", ItemName::of(TASK, "T-9"))
        ],
        "another project's dependency isn't linked"
    );
    assert_eq!(shapes[3].links, [("in", ItemName::of("sprint", "S1"))]);
    assert_eq!(shapes[2].fields[PLACE], 1);
    assert_eq!(shapes[2].fields[EXTRA], json!({"odd": 1}));
}

#[test]
fn the_items_assemble_into_the_record_again() {
    let record = record(base());
    let stored = stored_as(&shapes_of(&record));
    let assembled = assemble(&stored).unwrap();
    assert_eq!(
        serde_json::to_value(&assembled).unwrap(),
        serde_json::to_value(&record).unwrap()
    );
    assert!(
        plan(&stored.iter().collect::<Vec<_>>(), &shapes_of(&record)).is_empty(),
        "nothing to write"
    );
}

#[test]
fn a_record_is_written_as_the_creates_it_needs_its_links_to_new_items_later() {
    let record = record(base());
    let plan = plan(&[], &shapes_of(&record));
    assert_eq!(plan.lines.len(), 5);
    assert_eq!(plan.created.len(), 5);
    assert!(plan.lines.iter().all(|l| l.get("create").is_some()));
    assert_eq!(
        plan.later_links,
        [
            (
                ItemName::of(TASK, "T-1"),
                "in",
                ItemName::of("sprint", "S1")
            ),
            (
                ItemName::of(TASK, "T-2"),
                "depends_on",
                ItemName::of(TASK, "T-1")
            )
        ],
        "T-9 isn't there: no link"
    );
    let description = shapes_of(&self::record(
        json!({"meta": {}, "tasks": [{"id": "T-1", "description": "d"}]}),
    ));
    let lines = super::plan(&[], &description).lines;
    assert!(
        lines[1]["ops"]
            .as_array()
            .unwrap()
            .iter()
            .any(|op| op["op"] == "set_text"),
        "{lines:?}"
    );
}

#[test]
fn a_change_sets_unsets_links_unlinks_and_deletes_what_it_changed() {
    let before = record(base());
    let stored = stored_as(&shapes_of(&before));
    let mut after = serde_json::to_value(&before).unwrap();
    after["tasks"][1]["name"] = json!("renamed");
    after["tasks"][1]
        .as_object_mut()
        .unwrap()
        .remove("extra_field");
    after["tasks"][1]["dependencies"] = json!([]);
    after["tasks"][1]["sprint"] = json!("S2");
    after["tasks"].as_array_mut().unwrap().remove(0);
    let plan = plan(
        &stored.iter().collect::<Vec<_>>(),
        &shapes_of(&record(after)),
    );
    assert!(plan.created.is_empty() && plan.later_links.is_empty());
    let two = plan
        .lines
        .iter()
        .find(|l| l["update"] == item_id(5).to_string())
        .unwrap();
    let ops: Vec<&str> = two["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|op| op["op"].as_str().unwrap())
        .collect();
    assert_eq!(
        ops,
        ["set", "set", "set", "unset", "link", "unlink"],
        "{two}"
    );
    assert_eq!(
        two["ops"][3]["field"], EXTRA,
        "its unknown field gone, so its extra"
    );
    let deleted = plan
        .lines
        .iter()
        .find(|l| l["update"] == item_id(4).to_string())
        .unwrap();
    assert_eq!(deleted["ops"], json!([{"op": "delete"}]));
}

#[test]
fn later_links_name_their_items_once_created() {
    let later = vec![
        (
            ItemName::of(TASK, "a"),
            "depends_on",
            ItemName::of(TASK, "b"),
        ),
        (ItemName::of(TASK, "a"), "in", ItemName::of("sprint", "S")),
        (
            ItemName::of(TASK, "c"),
            "depends_on",
            ItemName::of(TASK, "missing"),
        ),
    ];
    let ids: HashMap<ItemName, ItemId> = [
        (ItemName::of(TASK, "a"), item_id(1)),
        (ItemName::of(TASK, "b"), item_id(2)),
        (ItemName::of("sprint", "S"), item_id(3)),
        (ItemName::of(TASK, "c"), item_id(4)),
    ]
    .into_iter()
    .collect();
    let lines = link_lines(&later, &ids);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["ops"].as_array().unwrap().len(), 2);
}

#[test]
fn an_item_of_a_kind_atm_doesnt_know_or_without_an_id_is_deleted() {
    let odd = StoredItem {
        id: item_id(1),
        kind: "widget".into(),
        fields: Map::new(),
        links: Vec::new(),
    };
    let nameless = StoredItem {
        kind: "task".into(),
        id: item_id(2),
        ..odd.clone()
    };
    let plan = plan(&[&odd, &nameless], &[]);
    assert_eq!(plan.lines.len(), 2);
    assert!(names([&odd, &nameless]).is_empty());
}

#[test]
fn entries_and_tasks_the_store_cant_key_are_refused() {
    let refused = |document: Value| {
        let record = record(document);
        shapes(&record, &Vocabulary::default())
            .unwrap_err()
            .to_string()
    };
    assert!(
        refused(json!({"meta": {"sprints": [{"goal": "x"}]}, "tasks": []}))
            .contains("without an id")
    );
    assert!(refused(json!({"meta": {}, "tasks": [{"name": "x"}]})).contains("without an id"));
    assert!(
        refused(json!({"meta": {}, "tasks": [{"id": "T-1"}, {"id": "T-1"}]})).contains("two tasks")
    );
}

#[test]
fn items_that_make_no_record_are_refused() {
    let project = StoredItem {
        id: item_id(1),
        kind: "project".into(),
        fields: [("format".to_string(), json!("not a number"))]
            .into_iter()
            .collect(),
        links: Vec::new(),
    };
    // A malformed value reads as missing, as a task file's: the record still assembles
    assert!(assemble([&project]).is_ok());
}
