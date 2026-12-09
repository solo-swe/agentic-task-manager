//! What a listing and each change of a workspace's projects is served as.

use serde_json::json;

use super::{
    AddedProject, ListedProject, ProjectList, PrunedProjects, Registration, RemovedProject,
};
use crate::ProjectEntry;

fn entry(id: &str) -> ProjectEntry {
    ProjectEntry::from_value(json!({"id": id, "path": format!("/work/{id}")})).expect("an entry")
}

#[test]
fn each_registration_is_served_by_its_name() {
    for (registration, name) in [
        (Registration::Added, "added"),
        (Registration::Updated, "updated"),
        (Registration::Unchanged, "unchanged"),
        (Registration::Removed, "removed"),
        (Registration::Unlisted, "unlisted"),
    ] {
        assert_eq!(registration.name(), name);
        assert_eq!(serde_json::to_value(registration).unwrap(), json!(name));
    }
}

#[test]
fn a_list_gives_each_entry_with_whether_it_is_missing() {
    let list = ProjectList {
        projects: vec![
            ListedProject {
                entry: entry("a"),
                missing: false,
            },
            ListedProject {
                entry: entry("b"),
                missing: true,
            },
        ],
        damaged: None,
    };
    assert_eq!(
        list.to_value(),
        json!({
            "projects": [
                {"id": "a", "path": "/work/a", "missing": false},
                {"id": "b", "path": "/work/b", "missing": true}
            ],
            "damaged": null
        })
    );
}

#[test]
fn an_addition_says_what_it_did_and_whether_it_set_the_project_up_only_when_it_could() {
    let added = AddedProject {
        result: Registration::Added,
        project: Some(entry("a")),
        damaged: Some("/state/default.json.damaged-1".into()),
        set_up: None,
    };
    assert_eq!(
        added.to_value(),
        json!({
            "result": "added", "project": {"id": "a", "path": "/work/a"},
            "damaged": "/state/default.json.damaged-1"
        })
    );
    let set_up = AddedProject {
        set_up: Some(true),
        project: None,
        ..added
    };
    let served = set_up.to_value();
    assert_eq!(
        (&served["set_up"], &served["project"]),
        (&json!(true), &json!(null))
    );
}

#[test]
fn a_removal_and_a_pruning_give_the_entries_that_went() {
    assert_eq!(
        RemovedProject {
            removed: entry("a"),
            damaged: None
        }
        .to_value(),
        json!({"removed": {"id": "a", "path": "/work/a"}, "damaged": null})
    );
    assert_eq!(
        PrunedProjects {
            removed: vec![entry("a"), entry("b")],
            damaged: None
        }
        .to_value(),
        json!({
            "removed": [{"id": "a", "path": "/work/a"}, {"id": "b", "path": "/work/b"}],
            "damaged": null
        })
    );
}
