use atm_common::TaskId;
use serde_json::json;

use super::super::add_component;
use super::super::test_support::{archived, cid, document, label, project, task_id};
use super::ComponentMove;

fn globs(list: &[&str]) -> Vec<String> {
    list.iter().map(|g| (*g).to_owned()).collect()
}

fn ids(list: &[&str]) -> Vec<TaskId> {
    list.iter().map(|id| task_id(id)).collect()
}

#[test]
fn a_label_becomes_the_component_on_every_task_of_both_files_and_leaves_the_labels() {
    let mut p = project(
        &json!([
            {"id": "T-1", "labels": ["ui", "x"]},
            {"id": "T-2", "labels": ["ui"], "components": ["ui"]},
            {"id": "T-3", "labels": ["x"]}
        ]),
        &json!([{"id": "T-0", "labels": ["ui"], "components": ["cli"]}]),
        &json!({"labels": [{"id": "ui", "label": "Dashboard"}, "x"]}),
    );
    let ui = label("ui");
    let (_, moved) = add_component(&mut p, &cid("ui"), None, &[], None, Some(&ui), false).unwrap();
    assert_eq!(
        moved,
        ComponentMove {
            from_label: ids(&["T-1", "T-2", "T-0"]),
            by_files: vec![],
        }
    );
    let doc = document(&p);
    assert_eq!(
        doc["tasks"][0],
        json!({
            "id": "T-1", "labels": ["x"], "components": ["ui"],
            "clocks": {"components": "1777622430000.0@a1", "labels": "1777622430000.0@a1"}
        })
    );
    assert_eq!(
        doc["tasks"][1],
        json!({"id": "T-2", "components": ["ui"], "clocks": {"labels": "1777622430000.0@a1"}})
    );
    assert_eq!(doc["tasks"][2], json!({"id": "T-3", "labels": ["x"]}));
    assert_eq!(
        archived(&p, "T-0"),
        json!({
            "id": "T-0", "components": ["cli", "ui"],
            "clocks": {"components": "1777622430000.0@a1", "labels": "1777622430000.0@a1"}
        })
    );
    assert_eq!(doc["meta"]["labels"], json!(["x"]));
}

#[test]
fn the_last_label_leaving_removes_the_list_and_an_undefined_label_a_task_has_moves_too() {
    let mut p = project(
        &json!([{"id": "T-1", "labels": ["ui"]}]),
        &json!([]),
        &json!({"labels": ["ui"]}),
    );
    add_component(
        &mut p,
        &cid("ui"),
        None,
        &[],
        None,
        Some(&label("ui")),
        false,
    )
    .unwrap();
    assert_eq!(document(&p)["meta"].get("labels"), None);
    let mut p = project(
        &json!([]),
        &json!([{"id": "T-0", "labels": ["cli"]}]),
        &json!({}),
    );
    let (_, moved) = add_component(
        &mut p,
        &cid("cli"),
        None,
        &[],
        None,
        Some(&label("cli")),
        false,
    )
    .unwrap();
    assert_eq!(moved.from_label, ids(&["T-0"]));
}

#[test]
fn a_label_defined_but_on_no_task_is_taken_and_moves_nothing() {
    let mut p = project(
        &json!([{"id": "T-1"}]),
        &json!([]),
        &json!({"labels": [{"id": "ui"}]}),
    );
    let (_, moved) = add_component(
        &mut p,
        &cid("ui"),
        None,
        &[],
        None,
        Some(&label("ui")),
        false,
    )
    .unwrap();
    assert_eq!(moved, ComponentMove::default());
    assert_eq!(document(&p)["meta"].get("labels"), None);
}

#[test]
fn assign_gives_the_component_to_the_tasks_whose_files_its_globs_match() {
    let mut p = project(
        &json!([
            {"id": "T-1", "files": ["dashboard/a.ts", "README.md"]},
            {"id": "T-2", "files": ["crates/x.rs"]},
            {"id": "T-3"},
            {"id": "T-4", "files": ["dashboard/b.ts"], "components": ["ui"]},
            {"id": "T-5", "notes": [{"kind": "handoff", "text": "Left: `dashboard/c.ts`."}]}
        ]),
        &json!([{"id": "T-0", "files": ["dashboard/old.ts"]}]),
        &json!({}),
    );
    let (_, moved) = add_component(
        &mut p,
        &cid("ui"),
        None,
        &globs(&["dashboard/**"]),
        None,
        None,
        true,
    )
    .unwrap();
    assert_eq!(
        moved.by_files,
        ids(&["T-1", "T-5", "T-0"]),
        "T-4 has it already"
    );
    let doc = document(&p);
    assert_eq!(doc["tasks"][0]["components"], json!(["ui"]));
    assert_eq!(doc["tasks"][1].get("components"), None);
    assert_eq!(archived(&p, "T-0")["components"], json!(["ui"]));
}

#[test]
fn a_task_without_an_id_is_left_as_it_is_and_listed_by_neither() {
    let mut p = project(
        &json!([{"files": ["dashboard/a.ts"]}, {"labels": ["ui"]}]),
        &json!([]),
        &json!({}),
    );
    let (_, moved) = add_component(
        &mut p,
        &cid("ui"),
        None,
        &globs(&["dashboard/**"]),
        None,
        Some(&label("ui")),
        true,
    )
    .unwrap();
    assert_eq!(moved, ComponentMove::default());
    let doc = document(&p);
    assert_eq!(doc["tasks"][0], json!({"files": ["dashboard/a.ts"]}));
    assert_eq!(doc["tasks"][1], json!({"labels": ["ui"]}));
}

#[test]
fn without_assign_the_globs_give_it_to_no_task() {
    let mut p = project(
        &json!([{"id": "T-1", "files": ["dashboard/a.ts"]}]),
        &json!([]),
        &json!({}),
    );
    let (_, moved) = add_component(
        &mut p,
        &cid("ui"),
        None,
        &globs(&["dashboard/**"]),
        None,
        None,
        false,
    )
    .unwrap();
    assert_eq!(moved, ComponentMove::default());
    assert_eq!(document(&p)["tasks"][0].get("components"), None);
}

#[test]
fn a_task_with_the_label_and_matching_files_counts_as_moved_from_the_label() {
    let mut p = project(
        &json!([{"id": "T-1", "labels": ["ui"], "files": ["dashboard/a.ts"]}]),
        &json!([]),
        &json!({}),
    );
    let (_, moved) = add_component(
        &mut p,
        &cid("ui"),
        None,
        &globs(&["dashboard/**"]),
        None,
        Some(&label("ui")),
        true,
    )
    .unwrap();
    assert_eq!(
        moved,
        ComponentMove {
            from_label: ids(&["T-1"]),
            by_files: vec![],
        }
    );
    assert_eq!(
        document(&p)["tasks"][0],
        json!({
            "id": "T-1", "files": ["dashboard/a.ts"], "components": ["ui"],
            "clocks": {"components": "1777622430000.0@a1", "labels": "1777622430000.0@a1"}
        })
    );
}
