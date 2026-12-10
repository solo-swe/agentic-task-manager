//! Sprints, releases and components stored again as the file had them: what a command didn't change is unchanged, and
//! the list keeps its place among the settings.

use serde_json::json;

use super::super::test_support::{meta_of, record};
use crate::{Component, ComponentId, Release, ReleaseId, Sprint, SprintId, Vocabulary};

fn sprint(name: &str) -> Sprint {
    Sprint::planned(SprintId::parse(name).unwrap())
}

fn release(id: &str) -> Release {
    Release::planned(ReleaseId::parse(id).unwrap())
}

#[test]
fn sprints_read_and_stored_again_leave_the_record_as_it_was() {
    let stored = json!({
        "meta": {"project": "P", "sprints": [{"id": "A", "x": 1}, {"goal": "G", "id": "B", "state": "active"}], "key": "K"},
        "tasks": []
    });
    let mut project = record(stored.clone());
    let sprints = Vocabulary::of_record(&project).unwrap().sprints;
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
    let mut sprints = Vocabulary::of_record(&project).unwrap().sprints;
    sprints[0].set_goal(Some("Ship".into()));
    sprints.insert(0, sprint("First"));
    project.set_sprints(&sprints);
    assert_eq!(
        meta_of(&project)["sprints"],
        json!([{"id": "First", "state": "planned"}, {"id": "A", "goal": "Ship"}])
    );
}

#[test]
fn releases_are_stored_as_the_file_had_them_but_for_what_changed() {
    let stored = json!({"meta": {"releases": [{"id": "1.0", "x": 1}, {"id": "2.0", "state": "released"}]}, "tasks": []});
    let mut project = record(stored.clone());
    let mut releases = Vocabulary::of_record(&project).unwrap().releases;
    project.set_releases(&releases);
    assert_eq!(
        serde_json::to_value(&project).unwrap(),
        stored,
        "no state is written for the one that had none"
    );
    releases[0].archive();
    releases.push(release("3.0"));
    project.set_releases(&releases);
    assert_eq!(
        meta_of(&project)["releases"],
        json!([
            {"id": "1.0", "x": 1, "state": "archived"},
            {"id": "2.0", "state": "released"},
            {"id": "3.0", "state": "planned"}
        ])
    );
    let mut none = record(json!({"tasks": []}));
    none.set_releases(&[release("1.0")]);
    assert_eq!(
        meta_of(&none)["releases"],
        json!([{"id": "1.0", "state": "planned"}])
    );
}

#[test]
fn components_are_stored_as_the_file_had_them_but_for_what_changed() {
    let stored = json!({"meta": {"components": [{"id": "cli"}, {"id": "ui", "paths": ["dashboard/**"]}]}, "tasks": []});
    let mut project = record(stored.clone());
    let mut components = Vocabulary::of_record(&project).unwrap().components;
    project.set_components(&components);
    assert_eq!(
        serde_json::to_value(&project).unwrap(),
        stored,
        "no paths are written for the one that had none"
    );
    components[0].set_label(Some("CLI".into()));
    components.push(Component::new(
        ComponentId::parse("docs").unwrap(),
        None,
        &[],
    ));
    project.set_components(&components);
    assert_eq!(
        meta_of(&project)["components"],
        json!([
            {"id": "cli", "label": "CLI"},
            {"id": "ui", "paths": ["dashboard/**"]},
            {"id": "docs", "paths": []}
        ])
    );
}

#[test]
fn a_project_without_sprints_gets_the_list() {
    let mut project = record(json!({"tasks": []}));
    project.set_sprints(&[sprint("A")]);
    assert_eq!(
        meta_of(&project)["sprints"],
        json!([{"id": "A", "state": "planned"}])
    );
    project.set_sprints(&[]);
    assert_eq!(meta_of(&project)["sprints"], json!([]));
}

#[test]
fn a_list_that_wasnt_one_of_sprints_is_replaced_whole() {
    let mut project = record(json!({"meta": {"sprints": [{"id": "A"}, 4], "key": "K"}}));
    project.set_sprints(&[sprint("B")]);
    assert_eq!(
        meta_of(&project),
        json!({"sprints": [{"id": "B", "state": "planned"}], "key": "K"})
    );
}
