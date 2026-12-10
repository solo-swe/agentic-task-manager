//! The folder a command runs in: its project opened once, when asked, and who works on it.

use std::path::Path;

use serde_json::json;

use super::test_project::{AGENT, folder, nowhere, printed};

#[test]
fn a_folder_without_a_project_has_no_task_data_to_read() {
    let mut empty = nowhere();
    assert_eq!(empty.path(), Path::new("/no/project/here"));
    assert!(empty.project().unwrap().store().list_tasks().is_err());
    assert_eq!(printed(), "");
}

#[test]
fn its_project_is_the_same_each_time_it_is_asked_for() {
    let mut f = folder(
        json!([{"id": "T-1", "labels": ["ui"]}]),
        json!([]),
        json!({}),
    );
    atm_lib::edit::relabel(f.project().unwrap(), "ui", "front").unwrap();
    let again = f.project().unwrap().store().document().unwrap().to_value();
    assert_eq!(again["tasks"][0]["labels"], json!(["front"]));
}

#[test]
fn a_named_agent_works_on_it_and_otherwise_whoever_runs_atm_here() {
    let mut f = folder(json!([]), json!([]), json!({}));
    assert_eq!(f.actor(None).to_string(), AGENT);
    assert_eq!(
        f.actor(Some("")).to_string(),
        AGENT,
        "an empty name names nobody"
    );
    assert_eq!(f.actor(Some("codex:b")).to_string(), "codex:b");
    let as_named = f.project_as(Some("codex:b")).unwrap();
    assert_eq!(
        as_named.actor().map(ToString::to_string),
        Some("codex:b".into())
    );
    let as_runner = f.project_as(None).unwrap();
    assert_eq!(
        as_runner.actor().map(ToString::to_string),
        Some(AGENT.into())
    );
}
