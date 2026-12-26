use atm_common::test_dir::TestDir;
use atm_common::test_path::absolute as made_up;
use atm_common::{Date, FieldChange};
use serde_json::json;

use super::test_project::{AGENT, folder, nowhere, printed, project_folder_in};
use super::{WorkingFolder, date_change, date_option};

#[test]
fn a_folder_runs_in_the_runtime_it_was_given_and_its_load_error_is_every_use_of_it() {
    let given = atm_lib::runtime::MemoryRuntime::default().runtime();
    let (here, there) = (made_up("nowhere"), made_up("elsewhere"));
    let folder = WorkingFolder::new(&here, Ok(given.clone()));
    let state = given.config().state_dir();
    assert_eq!(folder.runtime().unwrap().config().state_dir(), state);
    let elsewhere = folder.elsewhere(&there);
    assert_eq!(elsewhere.runtime().unwrap().config().state_dir(), state);

    let unread = atm_common::Error::Invalid("atm's configuration can't be read".into());
    let mut refused = WorkingFolder::new(&here, Err(unread.clone()));
    let message = Some(unread.to_string());
    assert_eq!(refused.runtime().err().map(|e| e.to_string()), message);
    assert_eq!(refused.workspaces().err().map(|e| e.to_string()), message);
    assert_eq!(refused.project().err().map(|e| e.to_string()), message);
    let elsewhere = refused.elsewhere(&there);
    assert_eq!(elsewhere.runtime().err().map(|e| e.to_string()), message);
}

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
    assert_eq!(empty.path(), super::test_project::nowhere_folder());
    assert!(empty.project().unwrap().data().settings().is_err());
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
    let again = json!(atm_lib::test_reads::working_tasks(f.project().unwrap()));
    assert_eq!(again[0]["labels"], json!(["front"]));
}

const SEVEN: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8007";
const THREE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003";
const UNKNOWN: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8009";

fn keyed() -> super::WorkingFolder<'static> {
    folder(
        json!([{"id": SEVEN, "number": 7, "status": "todo"}]),
        json!([{"id": THREE, "number": 3, "status": "done"}]),
        json!({"format": 2, "key": "ATM"}),
    )
}

#[test]
fn a_line_names_tasks_by_their_keys() {
    let mut f = keyed();
    assert_eq!(
        f.labeled(&format!("{SEVEN} waits on {THREE}, not {UNKNOWN}.")),
        format!("ATM-7 waits on ATM-3, not {UNKNOWN}.")
    );
    assert_eq!(f.labeled("no task here"), "no task here");
    f.say(&format!("Started {SEVEN}"));
    assert_eq!(printed(), "Started ATM-7\n");
    let line = format!("Started {SEVEN}");
    assert_eq!(nowhere().labeled(&line), line);
}

#[test]
fn a_line_said_names_tasks_by_their_keys_and_a_plain_one_is_only_cleaned() {
    let mut f = keyed();
    say!(f, "Started {SEVEN}");
    esay!(f, "warning: {THREE}\u{1b}]52;c;x\u{7}");
    put!(f, "{SEVEN}, ");
    put!(f.project().unwrap(), "{THREE}");
    println!("plain {SEVEN}\u{7}");
    eprintln!("plain {THREE}");
    let (out, err) = crate::output::printed();
    assert_eq!(out, format!("Started ATM-7\nATM-7, ATM-3plain {SEVEN}\n"));
    assert_eq!(err, format!("warning: ATM-3]52;c;x\nplain {THREE}\n"));
}

#[test]
fn a_folder_without_its_project_leaves_lines_as_they_are() {
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    dir.with_file(".agentic-task-manager/config", "store = cloud\n");
    assert_eq!(f.labeled("no task here"), "no task here");
    assert_eq!(f.labeled(SEVEN), SEVEN);
    say!(f, "Started {SEVEN}");
    assert_eq!(printed(), format!("Started {SEVEN}\n"));
}

#[test]
fn references_where_the_project_cant_be_opened_are_kept_as_ids_or_refused() {
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    dir.with_file(".agentic-task-manager/config", "store = cloud\n");
    let opening = f.project().map(|_| ()).unwrap_err();
    assert_eq!(f.resolved_one("T-1").unwrap().to_string(), "T-1");
    assert_eq!(f.resolved_one("not an id").unwrap_err(), opening);
    assert_eq!(f.project_with_problems().map(|_| ()).unwrap_err(), opening);
    assert_eq!(f.labeled(SEVEN), SEVEN);
}

#[test]
fn a_project_whose_data_has_problems_is_refused_unless_shown() {
    let cases = [
        (
            r#"{"meta": {"priorities": "x"}, "tasks": [1, {"id": "T-1;x"}]}"#,
            "task #1 isn't a task",
        ),
        (
            r#"{"tasks": [{"id": "T-2;x"}, {"id": "T-1;x"}]}"#,
            "task 'T-1;x': the ID 'T-1;x' has characters atm doesn't allow",
        ),
    ];
    for (file, first) in cases {
        let dir = TestDir::new();
        let mut f = project_folder_in(&dir);
        dir.with_file(".agentic-task-manager/tasks.json", file);
        let refused = f.project().map(|_| ()).unwrap_err().to_string();
        assert!(refused.starts_with(first), "{refused}");
        assert!(refused.ends_with("; run atm doctor"), "{refused}");
        assert!(f.project_as(None).is_err());
        let shown = f.project_with_problems().unwrap();
        assert!(shown.data().settings().is_ok());
        assert_ne!(atm_lib::test_reads::working_tasks(shown), []);
    }
}

#[test]
fn a_command_naming_tasks_is_refused_for_their_problems_and_the_files_not_for_another_tasks() {
    let malformed =
        r#"{"tasks": [{"id": "T-1", "dependencies": "T-2"}, {"id": "T-2"}, {"id": "T-3"}]}"#;
    let open = |file: &str| {
        let dir = TestDir::new();
        dir.with_file(".agentic-task-manager/tasks.json", file);
        dir
    };
    let dir = open(malformed);
    let mut other = project_folder_in(&dir);
    assert_eq!(other.resolved_one("T-2").unwrap().to_string(), "T-2");
    assert!(other.project().is_ok());
    assert!(other.project_as(None).is_ok());
    for named in [&["T-1"][..], &["T-3", "T-1"]] {
        let mut f = project_folder_in(&dir);
        let names: Vec<String> = named.iter().map(ToString::to_string).collect();
        let refused = f.resolved(&names).unwrap_err().to_string();
        assert!(refused.starts_with("task 'T-1': "), "{refused}");
        assert!(refused.ends_with("; run atm doctor"), "{refused}");
        assert!(f.project().is_err());
    }
    let mut naming_none = project_folder_in(&dir);
    assert!(naming_none.project().is_err());
    let file = open(r#"{"tasks": [1, {"id": "T-2"}]}"#);
    let mut f = project_folder_in(&file);
    assert_eq!(f.resolved_one("T-2").unwrap().to_string(), "T-2");
    let refused = f.project().map(|_| ()).unwrap_err().to_string();
    assert!(refused.starts_with("task #1 isn't a task"), "{refused}");
}

#[test]
fn a_project_whose_data_has_no_problems_is_worked_on() {
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    assert!(f.project().is_ok());
    dir.with_file(
        ".agentic-task-manager/tasks.json",
        r#"{"tasks": [{"id": "T-1"}]}"#,
    );
    let mut again = project_folder_in(&dir);
    assert_eq!(
        atm_lib::test_reads::working_tasks(again.project().unwrap()).len(),
        1
    );
}

#[test]
fn a_reference_resolves_to_its_tasks_id() {
    let mut f = keyed();
    assert_eq!(f.resolved_one("ATM-7").unwrap().to_string(), SEVEN);
    assert!(f.resolved_one("ATM-99").is_err());
}

#[test]
fn a_named_agent_works_on_it_and_otherwise_whoever_runs_atm_here() {
    let mut f = folder(json!([]), json!([]), json!({}));
    assert_eq!(f.actor(None).unwrap().to_string(), AGENT);
    assert_eq!(
        f.actor(Some("")).unwrap().to_string(),
        AGENT,
        "an empty name names nobody"
    );
    assert_eq!(f.actor(Some("codex:b")).unwrap().to_string(), "codex:b");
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
