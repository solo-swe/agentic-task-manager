//! Sprints stored again as the file had them: what a command didn't change is unchanged, and the list keeps its place
//! among the settings.

use serde_json::json;

use crate::{ProjectRecord, Sprint, SprintField, Vocabulary};

fn record(stored: serde_json::Value) -> ProjectRecord {
    ProjectRecord::from_value(stored).expect("a record")
}

#[test]
fn sprints_read_and_stored_again_leave_the_record_as_it_was() {
    let stored = json!({
        "meta": {"project": "P", "sprints": [{"id": "A", "x": 1}, {"goal": "G", "id": "B", "state": "active"}], "key": "K"},
        "tasks": []
    });
    let mut project = record(stored.clone());
    let sprints = Vocabulary::of_document(&project).unwrap().sprints;
    project.set_sprints(&sprints);
    assert_eq!(
        serde_json::to_string(&project).unwrap(),
        serde_json::to_string(&stored).unwrap(),
        "no state is written for the sprint that had none, and every field keeps its place"
    );
}

#[test]
fn a_changed_and_a_new_sprint_are_stored_in_the_order_given() {
    let mut project = record(json!({"meta": {"sprints": [{"id": "A"}]}, "tasks": []}));
    let mut sprints = Vocabulary::of_document(&project).unwrap().sprints;
    sprints[0].set(SprintField::Goal, "Ship");
    sprints.insert(0, Sprint::planned("First"));
    project.set_sprints(&sprints);
    assert_eq!(
        project.setting("sprints"),
        Some(&json!([{"id": "First", "state": "planned"}, {"id": "A", "goal": "Ship"}]))
    );
}

#[test]
fn a_project_without_sprints_gets_the_list() {
    let mut project = record(json!({"tasks": []}));
    project.set_sprints(&[Sprint::planned("A")]);
    assert_eq!(
        project.setting("sprints"),
        Some(&json!([{"id": "A", "state": "planned"}]))
    );
    project.set_sprints(&[]);
    assert_eq!(project.setting("sprints"), Some(&json!([])));
}
