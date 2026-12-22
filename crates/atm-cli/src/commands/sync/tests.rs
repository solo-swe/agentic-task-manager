//! `atm sync`: its line for each outcome, and a project whose tasks are files in git, in memory. The sync itself is
//! the sidedb store's to test.

use atm_lib::sync::{SyncOutcome, SyncSummary};
use serde_json::json;

use super::super::test_project::{JSON, TEXT, folder, printed, printed_json};
use super::{outcome_line, sync};

#[test]
fn a_sync_says_what_came_in_and_went_out_and_what_waits_for_a_person() {
    let synced = |pulled, pushed, unsettled| {
        outcome_line(&SyncOutcome::Synced(SyncSummary {
            pulled,
            pushed,
            unsettled,
        }))
    };
    assert_eq!(synced(0, 0, 0), "synced: 0 pulled, 0 pushed");
    assert_eq!(synced(3, 1, 0), "synced: 3 pulled, 1 pushed");
    assert_eq!(
        synced(2, 0, 1),
        "synced: 2 pulled, 0 pushed; 1 written on two machines apart, for a person to settle"
    );
}

#[test]
fn a_project_in_git_files_has_nothing_to_sync_said_or_as_json() {
    let tasks = json!([{"id": "T-1", "status": "todo", "name": "One"}]);
    let mut f = folder(tasks.clone(), json!([]), json!({}));
    sync(TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "nothing to sync: this project's tasks are files in git, carried by its pulls and pushes\n"
    );
    let mut f = folder(tasks, json!([]), json!({}));
    sync(JSON, &mut f).unwrap();
    assert_eq!(printed_json(), json!({"sync": "with_git"}));
}
