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

/// A folder whose project holds `list`, in the worktree `/wt/main` on `main`, its clone's records (claims, completed,
/// waiting, …) `records`.
pub fn folder_with_records(list: Value, records: Value) -> WorkingFolder<'static> {
    let store = MemoryStore::new(tasks(list), Vec::new(), &Map::new())
        .expect("a store")
        .with_claims(&object(records))
        .with_here("/wt/main", "main");
    WorkingFolder::with(Path::new(NOWHERE), on(store))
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
    WorkingFolder::with(Path::new(NOWHERE), on(store))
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

/// A folder of the test's own on disk, for what a command reads from its folder (a file an option names), removed
/// when the test ends.
pub struct TestDir(std::path::PathBuf);

impl TestDir {
    pub fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "atm-cli-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("the system's temporary folder is writable");
        Self(path)
    }

    /// The folder, with `text` in the file `name` (a path in it, its folders made).
    pub fn with_file(self, name: &str, text: &str) -> Self {
        let file = self.0.join(name);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).expect("the folder is writable");
        }
        std::fs::write(file, text).expect("the folder is writable");
        self
    }

    /// The folder as a command's, its project holding `list`, in an environment whose home folder and atm's state
    /// folder are in this one (`home`, `state`), so a command never reads or writes the user's.
    pub fn folder(&self, list: Value) -> WorkingFolder<'_> {
        WorkingFolder::with(&self.0, self.in_environment(project(list)))
    }

    /// [`Self::folder`], its project keeping its reviews in memory (a person's drafts, where an agent's review inbox
    /// is read to, in the state folder).
    pub fn review_folder(&self, list: Value) -> WorkingFolder<'_> {
        let reviews: atm_lib::project::GivenReviews = Arc::new(std::sync::Mutex::new(
            atm_lib::ReviewMemoryStore::new().with_clock(Arc::new(FixedClock::at_iso(NOW))),
        ));
        let project = self.in_environment(project(list)).with_reviews(reviews);
        WorkingFolder::with(&self.0, project)
    }

    fn in_environment(&self, project: Project) -> Project {
        let home = self.0.join("home").to_string_lossy().into_owned();
        let state = self.0.join("state").to_string_lossy().into_owned();
        project.with_environment(Arc::new(FakeEnvironment::of(&[
            ("HOME", &home),
            ("ATM_STATE_DIR", &state),
        ])))
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
