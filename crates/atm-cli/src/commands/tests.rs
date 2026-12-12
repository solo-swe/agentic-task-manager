//! The folder a command runs in: its project opened once, when asked, and who works on it.

use std::path::Path;

use atm_common::test_dir::TestDir;
use atm_common::{Date, FieldChange};
use serde_json::json;

use super::test_project::{AGENT, folder, nowhere, printed, project_folder_in};
use super::{Labeler, WorkingFolder, date_change, date_option, relabeled};

/// The loader of a folder a unit test gives its runtime: never called, as the runtime is there
pub(super) fn given_its_runtime() -> atm_common::Result<atm_lib::AtmRuntime> {
    unreachable!("a unit test's folder is given its runtime")
}

/// How often [`counted_load`] ran
static LOADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A loader of the test runtime, counting its calls
#[allow(
    clippy::unnecessary_wraps,
    reason = "a folder's loader, which may refuse, as the real one does"
)]
fn counted_load() -> atm_common::Result<atm_lib::AtmRuntime> {
    LOADS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Ok(atm_lib::runtime::MemoryRuntime::default().runtime())
}

/// A loader that can't load: atm's configuration unreadable
fn refused_load() -> atm_common::Result<atm_lib::AtmRuntime> {
    Err(atm_common::Error::Invalid(
        "atm's configuration can't be read".into(),
    ))
}

/// ATM-987: a folder loads its runtime with the loader it was given, once, when first asked for (another folder made
/// from it before then loads with the same loader); a loader's refusal is the folder's
#[test]
fn a_folder_loads_its_runtime_once_by_its_loader_when_first_asked() {
    let folder = WorkingFolder::loading(Path::new("/nowhere"), counted_load);
    let before = LOADS.load(std::sync::atomic::Ordering::SeqCst);
    let elsewhere = folder.elsewhere(Path::new("/elsewhere"));
    assert_eq!(LOADS.load(std::sync::atomic::Ordering::SeqCst), before);
    folder.runtime().unwrap();
    folder.runtime().unwrap();
    assert_eq!(LOADS.load(std::sync::atomic::Ordering::SeqCst), before + 1);
    elsewhere.runtime().unwrap();
    assert_eq!(LOADS.load(std::sync::atomic::Ordering::SeqCst), before + 2);
    let refused = WorkingFolder::loading(Path::new("/nowhere"), refused_load);
    assert_eq!(
        refused.runtime().err().map(|e| e.to_string()),
        Some("atm's configuration can't be read".to_string())
    );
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

const SEVEN: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8007";
const THREE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003";
const UNKNOWN: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8009";

/// A keys-format project: ATM-7 in its task file, ATM-3 archived
fn keyed() -> super::WorkingFolder<'static> {
    folder(
        json!([{"id": SEVEN, "number": 7, "status": "todo"}]),
        json!([{"id": THREE, "number": 3, "status": "done"}]),
        json!({"format": 2, "key": "ATM"}),
    )
}

/// A line names each task by its key, archived ones too; a UUID that names no task, and a line without one, stay as
/// they are; what is said is printed so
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
    // Without a project, as it is
    let line = format!("Started {SEVEN}");
    assert_eq!(nowhere().labeled(&line), line);
}

/// `dir` holding the keys-format project of [`keyed`] in its task file (ATM-7; ATM-3 archived), and a folder on it
fn keyed_folder_in(dir: &TestDir) -> WorkingFolder<'_> {
    let folder = project_folder_in(dir);
    let tasks = json!({"meta": {"format": 2, "key": "ATM", "next_number": 8},
                       "tasks": [{"id": SEVEN, "number": 7, "status": "todo"}]});
    dir.with_file(".agentic-task-manager/tasks.json", tasks.to_string());
    let archive = json!({"tasks": [{"id": THREE, "number": 3, "status": "done"}]});
    dir.with_file(
        ".agentic-task-manager/tasks-archive.json",
        archive.to_string(),
    );
    folder
}

/// A labeler reads its folder's project once: a line names its tasks by their keys; without a project, a line stays
/// as it is
#[test]
fn a_labeler_names_its_projects_tasks_by_their_keys() {
    let dir = TestDir::new();
    let labeler = Labeler::open(&keyed_folder_in(&dir));
    assert_eq!(
        labeler.text(&format!("{SEVEN} after {THREE}")),
        "ATM-7 after ATM-3"
    );
    assert_eq!(labeler.text("no task here"), "no task here");
    let empty = TestDir::new();
    let none = Labeler::open(&in_runtime_without_project(&empty));
    assert_eq!(none.text(SEVEN), SEVEN);
    assert!(none.stale(), "a labeler without a project is opened again");
    // A folder whose project can't be opened (its settings name a store atm doesn't know): no project at all, every
    // UUID one it doesn't know
    let unreadable = TestDir::new();
    let folder = project_folder_in(&unreadable);
    unreadable.with_file(".agentic-task-manager/config", "store = cloud\n");
    let unopened = Labeler::open(&folder);
    assert!(unopened.project.is_none());
    assert_eq!(unopened.labels(SEVEN), (SEVEN.to_string(), true));
    assert!(unopened.stale());
    // Text after the last UUID, long enough to hold one, is kept as it is
    let tail = format!("{SEVEN} and then a long tail with no task in it at all");
    assert_eq!(
        labeler.text(&tail),
        "ATM-7 and then a long tail with no task in it at all"
    );
}

/// The process's labeler is kept for its folder while its task file is as it read it; another folder, a task file
/// written since, or a task it doesn't know opens it again
#[test]
fn the_process_labeler_is_opened_again_only_when_it_must() {
    let dir = TestDir::new();
    let folder = keyed_folder_in(&dir);
    let opened = std::cell::Cell::new(0);
    let open = |_: &Path| {
        opened.set(opened.get() + 1);
        Labeler::open(&folder)
    };
    let mut shared = None;
    let line = format!("Started {SEVEN}");
    assert_eq!(
        relabeled(&mut shared, dir.path(), &line, open),
        "Started ATM-7"
    );
    assert_eq!(
        relabeled(&mut shared, dir.path(), &line, open),
        "Started ATM-7"
    );
    assert_eq!(opened.get(), 1, "kept");
    let _ = relabeled(&mut shared, Path::new("/elsewhere"), &line, open);
    assert_eq!(opened.get(), 2, "another folder");
    let _ = relabeled(&mut shared, dir.path(), &line, open);
    assert_eq!(opened.get(), 3, "back to this one");
    let unknown = format!("Started {UNKNOWN}");
    assert_eq!(relabeled(&mut shared, dir.path(), &unknown, open), unknown);
    assert_eq!(opened.get(), 4, "a task it doesn't know: once more");
    let tasks = json!({"meta": {"format": 2, "key": "ATM", "next_number": 10},
                       "tasks": [{"id": SEVEN, "number": 7, "status": "todo"}, {"id": UNKNOWN, "number": 9, "status": "todo"}]});
    dir.with_file(".agentic-task-manager/tasks.json", tasks.to_string());
    assert_eq!(
        relabeled(&mut shared, dir.path(), &unknown, open),
        "Started ATM-9"
    );
    assert_eq!(opened.get(), 5, "the task file was written");
}

/// A line through the process's labeler: one without a UUID never opens it, one with one is labeled
#[test]
fn a_line_is_labeled_by_the_process_labeler_only_when_it_names_a_task() {
    let dir = TestDir::new();
    let folder = keyed_folder_in(&dir);
    let opened = std::cell::Cell::new(0);
    let open = |_: &Path| {
        opened.set(opened.get() + 1);
        Labeler::open(&folder)
    };
    assert_eq!(
        super::labeled_with(dir.path(), "no task here", open),
        "no task here"
    );
    assert_eq!(opened.get(), 0, "not opened for a line without a task");
    assert_eq!(super::labeled_with(dir.path(), SEVEN, open), "ATM-7");
}

/// A folder in an atm with no project there
fn in_runtime_without_project(dir: &TestDir) -> WorkingFolder<'_> {
    let runtime = atm_lib::runtime::MemoryRuntime::default().with_state_dir(dir.path());
    WorkingFolder::in_runtime(dir.path(), runtime.runtime(), Some(AGENT.into()))
}

/// Where the project can't be opened (its settings name a store atm doesn't know), references that are IDs are kept
/// as given, for the command to report; one that can't be an ID is refused with why the project can't be opened
#[test]
fn references_where_the_project_cant_be_opened_are_kept_as_ids_or_refused() {
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    dir.with_file(".agentic-task-manager/config", "store = cloud\n");
    let opening = f.project().map(|_| ()).unwrap_err();
    assert_eq!(f.resolved_one("T-1").unwrap().to_string(), "T-1");
    assert_eq!(f.resolved_one("not an id").unwrap_err(), opening);
    assert_eq!(f.tolerant_project().map(|_| ()).unwrap_err(), opening);
    assert_eq!(f.labeled(SEVEN), SEVEN);
}

/// A task file with problems is read as the dashboard reads it
#[test]
fn a_tolerant_project_reads_a_task_file_with_problems() {
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    dir.with_file(
        ".agentic-task-manager/tasks.json",
        r#"{"meta": {}, "tasks": [1]}"#,
    );
    assert_eq!(
        f.tolerant_project()
            .unwrap()
            .store()
            .list_tasks()
            .unwrap()
            .len(),
        0
    );
}

/// A task named by its key is its UUID; one that names none is refused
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
