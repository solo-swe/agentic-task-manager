//! The folder a command runs in: its project opened once, when asked, and who works on it.

use std::path::Path;

use atm_common::{Date, FieldChange};
use serde_json::json;

use super::test_project::{AGENT, folder, nowhere, printed};
use super::{date_change, date_option};

#[test]
fn a_date_option_is_a_day_or_refused_naming_the_option() {
    assert_eq!(
        date_option("due", "2026-06-01").unwrap().as_str(),
        "2026-06-01"
    );
    for bad in ["", "June", "2026-6-1", "2026/06/01"] {
        assert_eq!(
            date_option("due", bad).unwrap_err().to_string(),
            format!("--due '{bad}': use a date, YYYY-MM-DD")
        );
    }
}

#[test]
fn a_date_option_keeps_removes_or_sets_its_field() {
    assert_eq!(date_change("target", None).unwrap(), FieldChange::Keep);
    assert_eq!(
        date_change("target", Some("")).unwrap(),
        FieldChange::Remove
    );
    assert_eq!(
        date_change("target", Some("2026-12-01")).unwrap(),
        FieldChange::Set(Date::parse("2026-12-01").unwrap())
    );
    assert_eq!(
        date_change("target", Some("soon")).unwrap_err().to_string(),
        "--target 'soon': use a date, YYYY-MM-DD"
    );
}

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
    let label = |name: &str| atm_common::Label::parse(name).unwrap();
    atm_lib::edit::relabel(f.project().unwrap(), &label("ui"), &label("front")).unwrap();
    let again = serde_json::to_value(f.project().unwrap().store().record().unwrap()).unwrap();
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
