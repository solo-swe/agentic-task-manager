//! What the user opened is read from what the file holds, whatever else it holds, in the order they opened it, and
//! written back with it; a file from before ADR-013 still reads, and is still written for an older atm.

use serde_json::{Value, json};

use super::{AccessRecord, KEPT};
use crate::{ProjectId, WorkspaceId};

/// The record the file's `stored` is, as its reader takes it: anything but an object holds nothing.
fn record_of(stored: Value) -> AccessRecord {
    serde_json::from_value(stored).unwrap_or_default()
}

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

fn p(id: &str) -> ProjectId {
    ProjectId::parse(id).unwrap()
}

#[test]
fn nothing_was_opened_in_an_empty_or_unusable_file() {
    for stored in [
        json!(null),
        json!([]),
        json!({}),
        json!({"workspace": 7, "projects": "all"}),
        json!({"accessed": {"workspaces": "x", "projects": []}}),
    ] {
        let record = record_of(stored.clone());
        assert_eq!(record.workspaces(), Vec::<WorkspaceId>::new(), "{stored}");
        assert_eq!(
            record.projects_in(&w("default")),
            Vec::<ProjectId>::new(),
            "{stored}"
        );
    }
}

#[test]
fn a_file_from_before_gives_the_last_workspace_and_each_ones_last_project() {
    let record = record_of(json!({"workspace": "home", "projects": {"home": "p2", "work": "p1"}}));
    assert_eq!(record.workspaces(), vec![w("home")]);
    assert_eq!(record.projects_in(&w("work")), vec![p("p1")]);
    assert_eq!(record.projects_in(&w("lab")), Vec::<ProjectId>::new());
}

#[test]
fn what_is_opened_goes_first_once_and_older_atm_still_reads_the_last() {
    let mut record = record_of(json!({"workspace": "home", "extra": [1]}));
    record.open(&w("work"), Some(&p("a")));
    record.open(&w("work"), Some(&p("b")));
    record.open(&w("home"), None);
    record.open(&w("work"), Some(&p("a")));
    assert_eq!(record.workspaces(), vec![w("work"), w("home")]);
    assert_eq!(record.projects_in(&w("work")), vec![p("a"), p("b")]);
    let stored = json!(record);
    assert_eq!(stored["workspace"], "work");
    assert_eq!(stored["projects"], json!({"work": "a"}));
    assert_eq!(stored["extra"], json!([1]), "what atm doesn't know stays");
}

/// A record of the workspaces opened with no projects yet starts their lists at the first one opened
#[test]
fn a_project_opened_after_only_workspaces_were_is_the_first_of_its_list() {
    let mut record = record_of(json!({"accessed": {"workspaces": ["work"]}}));
    record.open(&w("work"), Some(&p("a")));
    assert_eq!(record.projects_in(&w("work")), vec![p("a")]);
    assert_eq!(record.workspaces(), vec![w("work")]);
}

#[test]
fn a_workspace_renamed_keeps_its_place_and_projects_and_one_deleted_drops_them() {
    let mut record = AccessRecord::default();
    record.open(&w("lab"), Some(&p("x")));
    record.open(&w("work"), Some(&p("a")));
    record.moved(&w("lab"), Some(&w("research")));
    assert_eq!(record.workspaces(), vec![w("work"), w("research")]);
    assert_eq!(record.projects_in(&w("research")), vec![p("x")]);
    record.moved(&w("work"), None);
    assert_eq!(record.workspaces(), vec![w("research")]);
    assert_eq!(record.projects_in(&w("work")), Vec::<ProjectId>::new());
    assert_eq!(json!(record)["workspace"], "research");
    record.moved(&w("research"), None);
    assert_eq!(
        json!(record).get("workspace"),
        None,
        "none opened, none written"
    );
}

#[test]
fn a_file_atm_wrote_is_written_back_byte_for_byte() {
    let mut record = AccessRecord::default();
    record.open(&w("lab"), Some(&p("x")));
    record.open(&w("work"), Some(&p("a")));
    let text = serde_json::to_string(&record).unwrap();
    assert_eq!(
        text,
        r#"{"workspace":"work","projects":{"lab":"x","work":"a"},"accessed":{"workspaces":["work","lab"],"projects":{"lab":["x"],"work":["a"]}}}"#
    );
    let read: AccessRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), text);
    let older = r#"{"extra":[1],"projects":{"home":"p2"},"workspace":"home"}"#;
    let read: AccessRecord = serde_json::from_str(older).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), older);
}

/// A field of the wrong type reads as absent, is written back until what was opened is written over it, and goes
/// when nothing is left to write there
#[test]
fn a_malformed_field_reads_as_absent_and_is_kept_until_written_over() {
    let text = r#"{"workspace":7,"projects":"all","accessed":[]}"#;
    let mut record: AccessRecord = serde_json::from_str(text).unwrap();
    assert_eq!(record.workspaces(), Vec::<WorkspaceId>::new());
    assert_eq!(serde_json::to_string(&record).unwrap(), text);
    record.moved(&w("lab"), None);
    assert_eq!(
        serde_json::to_string(&record).unwrap(),
        r#"{"projects":{},"accessed":{"workspaces":[],"projects":{}}}"#
    );
}

#[test]
fn ids_that_arent_ids_are_left_out_and_old_ones_fall_off_the_end() {
    let record = record_of(json!({"accessed": {"workspaces": [".x", "work", 3]}}));
    assert_eq!(record.workspaces(), vec![w("work")]);
    let mut record = AccessRecord::default();
    for n in 0..=KEPT {
        record.open(&w(&format!("w{n}")), None);
    }
    let kept = record.workspaces();
    assert_eq!(kept.len(), KEPT);
    assert_eq!(kept[0], w(&format!("w{KEPT}")));
    assert!(!kept.contains(&w("w0")), "the oldest fell off");
}

/// A list of what was opened that holds what isn't an ID is named whole: it is an object of lists
#[test]
fn a_record_names_its_malformed_fields_not_those_it_doesnt_know() {
    let record =
        record_of(json!({"workspace": 7, "custom": 1, "accessed": {"workspaces": ["work", 3]}}));
    assert_eq!(
        crate::json_record::held_by_name(&record.malformed_fields()),
        [
            ("workspace", "7".into()),
            ("accessed", r#"{"workspaces":["work",3]}"#.into())
        ]
    );
}
