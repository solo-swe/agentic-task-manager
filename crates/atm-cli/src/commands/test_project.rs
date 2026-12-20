//! A project in memory, for the commands' unit tests (ATM-918): a command runs on it as it would on the project in its
//! folder, in an atm of memory parts ([`MemoryRuntime`]), with no files, no git and no other process, worked on by an
//! agent at a fixed time; what it printed is [`crate::output::printed`].

use std::path::Path;
use std::sync::Arc;

use atm_common::environment::FakeEnvironment;
use atm_common::test_dir::TestDir;
use atm_common::{FakeProcesses, Task};
use atm_lib::runtime::MemoryRuntime;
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
/// the folder again finds nothing rather than this repository's. Made up, absolute on every platform (ATM-994).
pub fn nowhere_folder() -> &'static Path {
    static NOWHERE: std::sync::LazyLock<std::path::PathBuf> =
        std::sync::LazyLock::new(|| atm_common::test_path::absolute("no/project/here"));
    &NOWHERE
}

/// A folder whose project holds `list` and `meta`, and whose archive holds `archive`.
pub fn folder(list: Value, archive: Value, meta: Value) -> WorkingFolder<'static> {
    in_memory(nowhere_folder(), &runtime_of(store(list, archive, meta)))
}

/// A folder whose project holds `list`, in the worktree `/wt/main` on `main`, its clone's records (claims, completed,
/// waiting, …) `records`.
pub fn folder_with_records(list: Value, records: Value) -> WorkingFolder<'static> {
    folder_with_records_among(list, records, FakeProcesses::default()).0
}

/// [`folder_with_records`], in an atm among `processes`, given back to see what was started.
pub fn folder_with_records_among(
    list: Value,
    records: Value,
    processes: FakeProcesses,
) -> (WorkingFolder<'static>, Arc<FakeProcesses>) {
    let store = MemoryStore::new(tasks(list), Vec::new(), &Map::new())
        .expect("a store")
        .with_claims(&object(records))
        .with_here("/wt/main", "main");
    let runtime = runtime_of(store).among(processes);
    let processes = Arc::clone(runtime.processes());
    (in_memory(nowhere_folder(), &runtime), processes)
}

/// A folder whose project holds `list` and `meta`, its inbox `items` (its archive empty).
pub fn folder_with_inbox(list: Value, items: Value, meta: Value) -> WorkingFolder<'static> {
    use atm_common::inbox::Inbox;
    let next = items.as_array().map_or(0, Vec::len) + 1;
    let mut stored = json!({"version": 1, "next": next});
    stored["items"] = items;
    let inbox = Inbox::read(stored).expect("an inbox");
    let store = MemoryStore::new(tasks(list), Vec::new(), &object(meta))
        .expect("a store")
        .with_inbox(inbox, Inbox::empty());
    in_memory(nowhere_folder(), &runtime_of(store))
}

/// A folder whose project holds `list`, its version control `repository` (a fake: its files and commits).
pub fn folder_in_repository(
    list: Value,
    repository: &atm_lib::FakeRepository,
) -> WorkingFolder<'static> {
    let runtime = runtime_of(store(list, json!([]), json!({}))).with_vcs("p1", repository.handle());
    in_memory(nowhere_folder(), &runtime)
}

/// An atm at [`NOW`] whose `default` workspace lists two projects: `p1` with the settings `meta`, and `p2` with
/// `other_meta`, neither with tasks. A folder on either is [`folder_on`].
pub fn two_projects(meta: Value, other_meta: Value) -> MemoryRuntime {
    runtime_of(store(json!([]), json!([]), meta)).listing(
        "default",
        "p2",
        store(json!([]), json!([]), other_meta),
    )
}

/// A folder on project `id` of `runtime`, worked on by `actor`.
pub fn folder_on(runtime: &MemoryRuntime, id: &str, actor: &str) -> WorkingFolder<'static> {
    WorkingFolder::with(
        nowhere_folder(),
        runtime.runtime(),
        runtime.open(id).with_actor(Some(actor.into())),
    )
}

/// A claim on `task` by `agent` in `/wt/main`, its lease running out at `until`.
pub fn claim(task: &str, agent: &str, until: &str) -> Value {
    json!({"task": task, "agent": agent, "branch": "main", "worktree": "/wt/main",
           "claimed_at": "2026-01-02T00:00:00Z", "lease_expires_at": until})
}

/// A folder that holds no project, in the test runtime ([`MemoryRuntime`]: never the user's configuration, state
/// folder, git or processes): a command that reads or writes task data there fails, so one that only refuses or says
/// what it would do is seen not to.
pub fn nowhere() -> WorkingFolder<'static> {
    WorkingFolder::in_runtime(nowhere_folder(), MemoryRuntime::default().runtime(), None)
}

/// The project's settings now, as the task file has them (`meta`).
pub fn meta_now(folder: &mut WorkingFolder) -> Value {
    let record = folder
        .project()
        .expect("a project")
        .store()
        .record()
        .expect("a task file");
    serde_json::to_value(record.info()).expect("settings are JSON")
}

fn tasks(list: Value) -> Vec<Task> {
    serde_json::from_value(list).expect("a list of tasks")
}

fn object(value: Value) -> Map<String, Value> {
    serde_json::from_value(value).expect("an object")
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
    MemoryRuntime::of(store).at_iso(NOW)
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
    serde_json::to_value(project.store().record().expect("a task file")).expect("a record is JSON")
        ["tasks"]
        .clone()
}

/// The archived tasks, as stored.
pub fn archived_tasks(project: &Project) -> Value {
    json!(project.store().list_archived().expect("an archive"))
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
    in_dir(dir, runtime_of(store(list, json!([]), json!({}))))
}

/// [`folder_in`], its project keeping its reviews in memory on the test's clock (a person's drafts, where an agent's
/// review inbox is read to, in the state folder).
pub fn review_folder_in(dir: &TestDir, list: Value) -> WorkingFolder<'_> {
    in_dir(dir, reviews_in_memory(list))
}

/// [`review_folder_in`], with its runtime's clock, which a command waits on (`review wait`, `review watch`): a test
/// scripts what happens meanwhile (`FixedClock::meanwhile`).
pub fn review_folder_on_clock(
    dir: &TestDir,
    list: Value,
) -> (WorkingFolder<'_>, Arc<atm_common::FixedClock>) {
    let runtime = reviews_in_memory(list);
    let clock = Arc::clone(runtime.clock());
    (in_dir(dir, runtime), clock)
}

/// [`review_folder_in`], its version control `repository` (a fake: its files, commits and submodules), which a
/// review's rounds are made from.
pub fn review_folder_in_repository<'a>(
    dir: &'a TestDir,
    list: Value,
    repository: &atm_lib::FakeRepository,
) -> WorkingFolder<'a> {
    in_dir(
        dir,
        reviews_in_memory(list).with_vcs("p1", repository.handle()),
    )
}

/// Who reviews a test project's reviews.
pub const PERSON: &str = "Hakan Serce";

/// [`review_folder_in`], its project's T-1 in review by [`AGENT`] (CR-1, waiting on [`PERSON`]) and T-2 in progress.
pub fn folder_with_review(dir: &TestDir) -> WorkingFolder<'_> {
    use atm_lib::reviews::{self, Actor, NewReview, NewRound, RoundKind, Status};
    let mut f = review_folder_in(
        dir,
        json!([
            {"id": "T-1", "name": "One", "type": "feature", "status": "in_review", "started_by": AGENT},
            {"id": "T-2", "name": "Two", "type": "feature", "status": "in_progress", "started_by": AGENT}
        ]),
    );
    let project = f.project().expect("the project");
    reviews::store(project)
        .expect("its reviews")
        .create_review(NewReview {
            title: "The change".into(),
            summary: "What it does.".into(),
            tasks: vec![atm_common::TaskHandle::parse("T-1").expect("a task")],
            author: Some(Actor::from(AGENT)),
            reviewers: vec![Actor::from(PERSON)],
            baseline: None,
            status: Status::Waiting,
            first: NewRound {
                kind: RoundKind::Range {
                    base: "a".repeat(40),
                    head: "b".repeat(40),
                },
                submodule: None,
                // The file its range changes, as a round atm makes records it: a comment or draft goes on one
                // the round shows (ATM-1127)
                files: vec![atm_common::review::FileChange {
                    path: "src/a.rs".into(),
                    status: reviews::FileStatus::Modified,
                    binary: false,
                }],
                patch: reviews::Patch(String::new()),
                by: Actor::from(AGENT),
                note: None,
            },
        })
        .expect("CR-1");
    f
}

/// An atm whose project `p1` holds `list` and keeps its reviews in memory on the test's clock.
fn reviews_in_memory(list: Value) -> MemoryRuntime {
    let reviews =
        atm_lib::ReviewMemoryStore::new().with_clock(Arc::new(atm_common::FixedClock::at_iso(NOW)));
    runtime_of(store(list, json!([]), json!({})))
        .with_reviews("p1", Arc::new(std::sync::Mutex::new(reviews)))
}

/// `dir` as a command's folder holding a project in files of its own (its task folder, outside git, with no task file
/// yet), opened from the folder when a command first asks for it, in an atm at [`NOW`] set up as [`in_dir`]'s, run in
/// by [`AGENT`].
pub fn project_folder_in(dir: &TestDir) -> WorkingFolder<'_> {
    std::fs::create_dir_all(dir.path().join(atm_common::TASK_DIR)).expect("the task folder");
    let home = dir.path().join("home").to_string_lossy().into_owned();
    let state = dir.path().join("state");
    let environment =
        FakeEnvironment::of(&[("HOME", &home), ("ATM_STATE_DIR", &state.to_string_lossy())]);
    let runtime = MemoryRuntime::default()
        .at_iso(NOW)
        .with_state_dir(&state)
        .keeping_workspaces_in_state_folder()
        .in_environment(environment);
    WorkingFolder::in_runtime(dir.path(), runtime.runtime(), Some(AGENT.into()))
}

/// `dir` as a command's folder holding a project in files of its own, as [`project_folder_in`]'s, in an atm among
/// `processes` whose state folder is `dir/state`; with the atm, for a test to see what was started and stopped and to
/// script on its clock what happens meanwhile.
pub fn folder_among(dir: &TestDir, processes: FakeProcesses) -> (WorkingFolder<'_>, MemoryRuntime) {
    std::fs::create_dir_all(dir.path().join(atm_common::TASK_DIR)).expect("the task folder");
    let home = dir.path().join("home").to_string_lossy().into_owned();
    let state = dir.path().join("state");
    let environment =
        FakeEnvironment::of(&[("HOME", &home), ("ATM_STATE_DIR", &state.to_string_lossy())]);
    let runtime = MemoryRuntime::default()
        .at_iso(NOW)
        .with_state_dir(dir.path())
        .keeping_workspaces_in_state_folder()
        .in_environment(environment)
        .among(processes);
    let folder = WorkingFolder::in_runtime(dir.path(), runtime.runtime(), Some(AGENT.into()));
    (folder, runtime)
}

/// `dir` as a command's folder, in `runtime` (at [`NOW`]) with its workspaces kept in the files of its state folder in
/// `dir` (`state`, none listed yet) and its environment naming its home folder there too (`home`); its project
/// `runtime`'s, in memory.
fn in_dir(dir: &TestDir, runtime: MemoryRuntime) -> WorkingFolder<'_> {
    let home = dir.path().join("home").to_string_lossy().into_owned();
    let state = dir.path().join("state");
    let environment =
        FakeEnvironment::of(&[("HOME", &home), ("ATM_STATE_DIR", &state.to_string_lossy())]);
    let runtime = runtime
        .with_state_dir(dir.path())
        .keeping_workspaces_in_state_folder()
        .in_environment(environment);
    WorkingFolder::with(dir.path(), runtime.runtime(), opened(&runtime))
}
