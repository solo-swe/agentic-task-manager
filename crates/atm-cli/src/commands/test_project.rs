//! A project in memory, for the commands' unit tests (ATM-918): a command runs on it as it would on the project in its
//! folder, with no files, no git and no other process, worked on by an agent at a fixed time; what it printed is
//! [`crate::output::printed`].

use std::path::Path;
use std::sync::Arc;

use atm_common::Task;
use atm_common::clock::FixedClock;
use atm_common::environment::FakeEnvironment;
use atm_lib::{MemoryStore, Project};
use serde_json::{Map, Value, json};

use super::{Context, WorkingFolder};

/// The time a test project is at.
pub const NOW: &str = "2026-01-02T03:04:05Z";

/// Who works on a test project.
pub const AGENT: &str = "claude:a";

/// A command's options without `--json` or `--dry-run`.
pub const TEXT: Context = Context {
    json: false,
    dry_run: false,
};

/// A command's options with `--json`.
pub const JSON: Context = Context {
    json: true,
    dry_run: false,
};

/// A command's options with `--dry-run`.
pub const DRY: Context = Context {
    json: false,
    dry_run: true,
};

/// A path where there is no project, nor anything else: a test's folder is there, so what would open the project from
/// the folder again, or read the state folder, finds nothing rather than this repository's or the user's.
const NOWHERE: &str = "/no/project/here";

/// atm's state folder in a test project's environment: not there either.
pub const STATE: &str = "/no/state/here";

/// A folder whose project holds `list` and `meta`, and whose archive holds `archive`.
pub fn folder(list: Value, archive: Value, meta: Value) -> WorkingFolder<'static> {
    WorkingFolder::with(Path::new(NOWHERE), project_with(list, archive, meta))
}

/// A folder that holds no project: a command that reads or writes task data there fails, so one that only refuses or
/// says what it would do is seen not to.
pub fn nowhere() -> WorkingFolder<'static> {
    WorkingFolder::new(Path::new(NOWHERE))
}

/// The project's settings now, as stored (`meta`).
pub fn stored_meta(folder: &mut WorkingFolder) -> Value {
    folder
        .project()
        .expect("a project")
        .store()
        .document()
        .expect("a task file")
        .to_value()["meta"]
        .clone()
}

fn tasks(list: Value) -> Vec<Task> {
    match list {
        Value::Array(items) => items
            .into_iter()
            .map(|t| Task::from_value(t).expect("a task"))
            .collect(),
        other => panic!("not a list of tasks: {other}"),
    }
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not an object: {other}"),
    }
}

/// The project whose task file holds `list`, with nothing archived and no settings.
pub fn project(list: Value) -> Project {
    project_with(list, json!([]), json!({}))
}

/// The project whose task file holds `list` and `meta`, and whose archive holds `archive`.
pub fn project_with(list: Value, archive: Value, meta: Value) -> Project {
    on(MemoryStore::new(tasks(list), tasks(archive), &object(meta)).expect("a store"))
}

/// The project on `store`.
pub fn on(store: MemoryStore) -> Project {
    Project::with_store(Box::new(store))
        .with_actor(Some(AGENT.into()))
        .with_clock(Arc::new(FixedClock::at_iso(NOW)))
        .with_environment(Arc::new(FakeEnvironment::of(&[("ATM_STATE_DIR", STATE)])))
}

/// The tasks the project's task file holds now, as stored.
pub fn stored_tasks(project: &Project) -> Value {
    project.store().document().expect("a task file").to_value()["tasks"].clone()
}

/// The archived tasks, as stored.
pub fn archived_tasks(project: &Project) -> Value {
    Value::Array(
        project
            .store()
            .list_archived()
            .expect("an archive")
            .into_iter()
            .map(Task::to_value)
            .collect(),
    )
}

/// What the test printed on standard output since it last asked.
pub fn printed() -> String {
    crate::output::printed().0
}

/// What the test printed on standard output since it last asked, read as JSON.
pub fn printed_json() -> Value {
    serde_json::from_str(&printed()).expect("JSON printed")
}
