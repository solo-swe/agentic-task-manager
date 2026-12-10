//! A project in memory, for the commands' unit tests (ATM-918): a command runs on it as it would on the project in its
//! folder, in an atm of memory parts ([`MemoryRuntime`]), with no files, no git and no other process, worked on by an
//! agent at a fixed time; what it printed is [`crate::output::printed`].

use std::path::Path;
use std::sync::Arc;

use atm_common::Task;
use atm_common::environment::FakeEnvironment;
use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::schemes::MemoryProject;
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
/// the folder again finds nothing rather than this repository's.
const NOWHERE: &str = "/no/project/here";

/// A folder whose project holds `list` and `meta`, and whose archive holds `archive`.
pub fn folder(list: Value, archive: Value, meta: Value) -> WorkingFolder<'static> {
    in_memory(Path::new(NOWHERE), &runtime_of(store(list, archive, meta)))
}

/// A folder whose project holds `list`, in the worktree `/wt/main` on `main`, its clone's records (claims, completed,
/// waiting, …) `records`.
pub fn folder_with_records(list: Value, records: Value) -> WorkingFolder<'static> {
    let store = MemoryStore::new(tasks(list), Vec::new(), &Map::new())
        .expect("a store")
        .with_claims(&object(records))
        .with_here("/wt/main", "main");
    in_memory(Path::new(NOWHERE), &runtime_of(store))
}

/// A folder whose project holds `list` and `meta`, its inbox `items` (its archive empty).
pub fn folder_with_inbox(list: Value, items: Value, meta: Value) -> WorkingFolder<'static> {
    use atm_common::inbox::Inbox;
    let next = items.as_array().map_or(0, Vec::len) + 1;
    let mut stored = json!({"version": 1, "next": next});
    stored["items"] = items;
    let inbox = Inbox::from_value(stored).expect("an inbox");
    let store = MemoryStore::new(tasks(list), Vec::new(), &object(meta))
        .expect("a store")
        .with_inbox(inbox, Inbox::empty());
    in_memory(Path::new(NOWHERE), &runtime_of(store))
}

/// A claim on `task` by `agent` in `/wt/main`, its lease running out at `until`.
pub fn claim(task: &str, agent: &str, until: &str) -> Value {
    json!({"task": task, "agent": agent, "branch": "main", "worktree": "/wt/main",
           "claimed_at": "2026-01-02T00:00:00Z", "lease_expires_at": until})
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
        .record()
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
    opened(&runtime_of(store(list, archive, meta)))
}

fn store(list: Value, archive: Value, meta: Value) -> MemoryStore {
    MemoryStore::new(tasks(list), tasks(archive), &object(meta)).expect("a store")
}

/// An atm of memory parts at [`NOW`], its `default` workspace listing the project on `store` as `p1`.
fn runtime_of(store: MemoryStore) -> MemoryRuntime {
    MemoryRuntime::of(MemoryProject::new(store)).at_iso(NOW)
}

/// `runtime`'s project, worked on by [`AGENT`].
fn opened(runtime: &MemoryRuntime) -> Project {
    runtime.open("p1").with_actor(Some(AGENT.into()))
}

/// `path` as a command's folder, in `runtime`, its project `runtime`'s.
fn in_memory<'a>(path: &'a Path, runtime: &MemoryRuntime) -> WorkingFolder<'a> {
    WorkingFolder::with(path, runtime.runtime(), opened(runtime))
}

/// The tasks the project's task file holds now, as stored.
pub fn stored_tasks(project: &Project) -> Value {
    project.store().record().expect("a task file").to_value()["tasks"].clone()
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

/// What the test printed on standard error since it last asked.
pub fn printed_err() -> String {
    crate::output::printed().1
}

/// The command these words name, as clap reads them after the command group's name (`["state", "T-1", "done"]`).
pub fn command<C: clap::Subcommand>(words: &[&str]) -> C {
    #[derive(clap::Parser)]
    struct Line<C: clap::Subcommand> {
        #[command(subcommand)]
        command: C,
    }
    <Line<C> as clap::Parser>::try_parse_from(std::iter::once("atm").chain(words.iter().copied()))
        .unwrap_or_else(|e| panic!("{words:?}: {e}"))
        .command
}

/// `dir` as a command's folder (for what a command reads from its folder: a file an option names), its project
/// holding `list`, in an environment whose home folder and atm's state folder are in `dir` (`home`, `state`), so a
/// command never reads or writes the user's.
pub fn folder_in(dir: &TestDir, list: Value) -> WorkingFolder<'_> {
    in_dir(dir, MemoryProject::new(store(list, json!([]), json!({}))))
}

/// [`folder_in`], its project keeping its reviews in memory on the test's clock (a person's drafts, where an agent's
/// review inbox is read to, in the state folder).
pub fn review_folder_in(dir: &TestDir, list: Value) -> WorkingFolder<'_> {
    let reviews =
        atm_lib::ReviewMemoryStore::new().with_clock(Arc::new(atm_common::FixedClock::at_iso(NOW)));
    let project = MemoryProject::new(store(list, json!([]), json!({})))
        .with_reviews(Arc::new(std::sync::Mutex::new(reviews)));
    in_dir(dir, project)
}

/// `dir` as a command's folder, in an atm at [`NOW`] whose workspaces are kept in the files of its state folder in
/// `dir` (`state`, none listed yet) and whose environment names its home folder there too (`home`); its project
/// `project`, in memory.
fn in_dir(dir: &TestDir, project: MemoryProject) -> WorkingFolder<'_> {
    let home = dir.path().join("home").to_string_lossy().into_owned();
    let state = dir.path().join("state");
    let environment =
        FakeEnvironment::of(&[("HOME", &home), ("ATM_STATE_DIR", &state.to_string_lossy())]);
    let scheme = atm_lib::schemes::MemoryScheme::default().with("p1", project);
    let runtime = atm_lib::AtmRuntime::of(atm_lib::AtmConfig::new(state))
        .with_clock(Arc::new(atm_common::FixedClock::at_iso(NOW)))
        .with_environment(Arc::new(environment))
        .with_scheme(Arc::new(scheme));
    let address = atm_common::ProjectAddress::parse("memory:p1").expect("an address");
    let project = runtime
        .open_project(&address, false)
        .expect("the project")
        .with_actor(Some(AGENT.into()));
    WorkingFolder::with(dir.path(), runtime, project)
}
