use serde_json::json;

use super::*;
use atm_common::{CoordinationRecord, ProjectRecord};

/// What a task file holds that atm couldn't read, as (place, field, what it holds).
fn found_in(stored: &Value) -> Vec<(RecordPlace, &'static str, String)> {
    let record: ProjectRecord = serde_json::from_value(stored.clone()).unwrap();
    let read = serde_json::to_value(&record).unwrap();
    listed(of_task_file(stored, &read))
}

fn listed(found: Vec<MalformedValue>) -> Vec<(RecordPlace, &'static str, String)> {
    found
        .into_iter()
        .map(|value| {
            (
                value.place,
                value.field.name(),
                value.field.held().to_string(),
            )
        })
        .collect()
}

fn task(id: &str, at: usize) -> RecordPlace {
    RecordPlace::Task {
        id: Some(TaskId::parse(id).unwrap()),
        at,
    }
}

#[test]
fn a_file_atm_reads_whole_holds_nothing_malformed() {
    let stored = json!({
        "meta": {"project": "P", "review": "none", "statuses": [{"id": "todo", "label": "To do", "kind": "todo"},
            {"id": "doing", "kind": "active"}, {"id": "done", "kind": "done"}],
            "sprints": [{"id": "S1", "state": "active"}], "workflow": {"type": "direct"}},
        "tasks": [{"id": "T-1", "name": "One", "labels": ["a"], "custom": 5}]
    });
    assert_eq!(found_in(&stored), []);
}

#[test]
fn a_field_of_the_wrong_type_is_named_where_it_is() {
    let stored = json!({
        "meta": {"project": 5, "workflow": {"type": "direct", "max_rounds": "x"},
            "types": [{"id": "feature", "label": 3}, 7],
            "sprints": [{"id": "S1", "state": "bogus"}],
            "releases": [{"id": "v1", "target": "soon"}],
            "components": [{"id": "ui", "review": "sometimes"}]},
        "tasks": [{"id": "T-1", "name": ["x"], "labels": ["a", 2]}, "stray", {"name": "Two", "number": "n"}]
    });
    assert_eq!(
        found_in(&stored),
        [
            (RecordPlace::Settings, "project", "5".to_string()),
            (RecordPlace::Settings, "types", "7".to_string()),
            (RecordPlace::Workflow, "max_rounds", "'x'".to_string()),
            (
                RecordPlace::Term {
                    list: VocabList::Type,
                    at: 1,
                    id: Some("feature".into())
                },
                "label",
                "3".to_string()
            ),
            (
                RecordPlace::Sprint(SprintId::parse("S1").unwrap()),
                "state",
                "'bogus'".to_string()
            ),
            (
                RecordPlace::Release(ReleaseId::parse("v1").unwrap()),
                "target",
                "'soon'".to_string()
            ),
            (
                RecordPlace::Component(ComponentId::parse("ui").unwrap()),
                "review",
                "'sometimes'".to_string()
            ),
            (task("T-1", 1), "name", "[\"x\"]".to_string()),
            (task("T-1", 1), "labels", "2".to_string()),
            (RecordPlace::TaskList, "tasks", "'stray'".to_string()),
            (
                RecordPlace::Task { id: None, at: 2 },
                "number",
                "'n'".to_string()
            ),
        ]
    );
}

/// What a read fills in (a sprint report's lists it lacks) isn't something atm couldn't read, and doesn't move the
/// entries after it; an entry with nothing atm reads (no ID) is left out
#[test]
fn what_a_read_fills_in_is_no_malformed_value() {
    let stored = json!({
        "meta": {"sprints": [
            {"id": "S1", "state": "closed", "report": {"done": ["A"]}},
            {"goal": "no ID"},
            {"id": "S2", "state": "bogus"}
        ]},
        "tasks": []
    });
    assert_eq!(
        found_in(&stored),
        [
            (
                RecordPlace::Settings,
                "sprints",
                r#"{"goal":"no ID"}"#.to_string()
            ),
            (
                RecordPlace::Sprint(SprintId::parse("S2").unwrap()),
                "state",
                "'bogus'".to_string()
            ),
        ]
    );
}

/// A list's entry the read left out doesn't move the next ones: each is named at its place in the file
#[test]
fn an_entry_left_out_leaves_the_next_at_their_places() {
    let stored = json!({
        "meta": {"types": [7, {"id": "feature", "label": 3}, "x", {"id": "bug", "label": []}]},
        "tasks": [{"id": "T-1", "notes": [5, {"text": "t", "at": 1}]}]
    });
    let term = |at, id: &str| RecordPlace::Term {
        list: VocabList::Type,
        at,
        id: Some(id.into()),
    };
    assert_eq!(
        found_in(&stored),
        [
            (RecordPlace::Settings, "types", "7".to_string()),
            (RecordPlace::Settings, "types", "'x'".to_string()),
            (term(2, "feature"), "label", "3".to_string()),
            (term(4, "bug"), "label", "[]".to_string()),
            (task("T-1", 1), "notes", "5".to_string()),
        ]
    );
}

#[test]
fn null_and_unknown_fields_are_never_named() {
    let stored = json!({"meta": {"project": null, "extra": 5}, "tasks": [{"id": "T-1", "name": null, "x": [1]}]});
    assert_eq!(found_in(&stored), []);
}

#[test]
fn an_archived_task_is_named_in_the_archive() {
    let stored = json!({"tasks": [{"id": "T-9", "priority": 4}, 3]});
    let read: Vec<Task> = vec![serde_json::from_value(stored["tasks"][0].clone()).unwrap()];
    assert_eq!(
        listed(of_archive(&stored, &read)),
        [(
            RecordPlace::ArchivedTask {
                id: Some(TaskId::parse("T-9").unwrap()),
                at: 1
            },
            "priority",
            "4".to_string()
        )]
    );
}

#[test]
fn a_coordination_entry_names_its_section_and_task() {
    let stored =
        json!({"claims": {"T-1": {"agent": "a", "lease_expires_at": 5}}, "hints": {"x": 1}});
    let record: CoordinationRecord = serde_json::from_value(stored.clone()).unwrap();
    let read = serde_json::to_value(&record).unwrap();
    assert_eq!(
        listed(of_coordination(&stored, &read)),
        [(
            RecordPlace::Coordination {
                section: "claims",
                task: "T-1".into()
            },
            "lease_expires_at",
            "5".to_string()
        )]
    );
}
