//! A component renamed: the tasks of both files follow, a task listing both IDs keeps one, and what is refused.

use serde_json::json;

use super::super::test_support::{archived, document, project};
use super::{RenamedComponent, rename_component};
use crate::project::Project;

fn two_components() -> Project {
    project(
        &json!([
            {"id": "T-1", "components": ["ui"], "updated_at": "2026-01-01T00:00:00Z"},
            {"id": "T-2", "components": ["web", "ui"]},
            {"id": "T-3", "components": ["cli"]},
            {"id": "T-4"}
        ]),
        &json!([{"id": "T-0", "components": ["ui"]}]),
        &json!({"components": [
            {"id": "ui", "label": "UI", "paths": ["ui/**"], "review": "async"},
            {"id": "cli", "paths": []}
        ]}),
    )
}

#[test]
fn the_tasks_of_both_files_follow_and_the_rest_of_the_component_stays() {
    let mut p = two_components();
    assert_eq!(
        rename_component(&mut p, "ui", "dashboard").unwrap(),
        RenamedComponent {
            from: "ui".into(),
            to: "dashboard".into(),
            tasks: 2,
            archived: 1,
        }
    );
    let doc = document(&p);
    assert_eq!(
        doc["meta"]["components"][0],
        json!({"id": "dashboard", "label": "UI", "paths": ["ui/**"], "review": "async"})
    );
    // Its updated_at stays: the rename is the component's
    assert_eq!(
        doc["tasks"][0],
        json!({"id": "T-1", "components": ["dashboard"], "updated_at": "2026-01-01T00:00:00Z"})
    );
    assert_eq!(doc["tasks"][1]["components"], json!(["web", "dashboard"]));
    assert_eq!(doc["tasks"][2]["components"], json!(["cli"]));
    assert_eq!(archived(&p, "T-0")["components"], json!(["dashboard"]));
}

#[test]
fn a_task_listing_both_ids_keeps_one() {
    let mut p = project(
        &json!([{"id": "T-1", "components": ["ui", "web", "dashboard"]}]),
        &json!([]),
        &json!({"components": [{"id": "ui", "paths": []}]}),
    );
    rename_component(&mut p, "ui", "dashboard").unwrap();
    assert_eq!(
        document(&p)["tasks"][0]["components"],
        json!(["dashboard", "web"])
    );
}

#[test]
fn an_unknown_component_the_same_id_another_components_or_one_that_isnt_an_id_is_refused() {
    let mut p = two_components();
    let refused = |p: &mut Project, id: &str, new: &str| {
        rename_component(p, id, new).unwrap_err().to_string()
    };
    assert_eq!(
        refused(&mut p, "nope", "x"),
        "no component 'nope'; the components: ui, cli"
    );
    assert_eq!(refused(&mut p, "ui", "ui"), "the component is already 'ui'");
    assert_eq!(
        refused(&mut p, "ui", "cli"),
        "there is already a component 'cli'"
    );
    assert_eq!(
        refused(&mut p, "ui", "a b"),
        "'a b': a component ID is letters, digits, '.', '-' and '_' (at most 64)"
    );
    assert_eq!(document(&p)["meta"]["components"][0]["id"], json!("ui"));
    assert_eq!(document(&p)["tasks"][0]["components"], json!(["ui"]));
}
