use std::sync::Arc;

use atm_common::{
    ConfigValues, Error, FakeEnvironment, Instant, ProjectAddress, ProjectEntry, ProjectId,
    TASK_DIR, Task, WorkspaceId,
};
use atm_db::{MemoryStore, MemoryWorkspaceStore};
use serde_json::{Map, json};

use super::{AtmRuntime, MemoryRuntime};
use crate::{AtmConfig, ProjectRuntime};
use atm_common::test_dir::TestDir;

fn on_fakes(runtime: AtmRuntime) -> AtmRuntime {
    let git = atm_fs::git::scripted::ScriptedGit::new();
    runtime
        .with_processes(Arc::new(atm_common::FakeProcesses::default()))
        .with_git(atm_fs::git::Git::of(
            Arc::new(git) as Arc<dyn atm_fs::git::GitCommands>
        ))
}

const AT: Instant = Instant::from_unix_seconds(1_796_860_800);

const CLOCK: Instant = Instant::from_unix_seconds(1_000);

fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

#[test]
fn the_tests_times_are_the_ones_written() {
    assert_eq!(AT.to_string(), "2026-12-10T00:00:00Z");
}

fn memory(address: &str) -> ProjectAddress {
    ProjectAddress::parse(address).unwrap()
}

fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

fn app() -> MemoryStore {
    let task = serde_json::from_value::<Task>(json!({"id": "T-1", "name": "One"})).unwrap();
    MemoryStore::new(vec![task], Vec::new(), &Map::new()).unwrap()
}

fn also_listing(runtime: &AtmRuntime, workspace: &str, id: &str, address: &str) {
    runtime
        .workspace_store()
        .update(&workspace_named(workspace), &mut |record| {
            record.add(ProjectEntry::new(&project_named(id), id, address, AT));
            Ok(true)
        })
        .unwrap();
}

fn of_parts() -> AtmRuntime {
    let runtime = MemoryRuntime::of(app())
        .at(CLOCK)
        .in_environment(FakeEnvironment::of(&[("ATM_AGENT", "claude:x")]))
        .with_workspace("work")
        .runtime();
    also_listing(&runtime, "work", "p1", APP);
    runtime
}

const APP: &str = "memory:default.p1";

#[test]
fn a_real_runs_workspaces_are_kept_in_files_in_its_state_folder() {
    let dir = TestDir::new();
    let environment = FakeEnvironment::of(&[("ATM_STATE_DIR", dir.path().to_str().unwrap())]);
    let runtime =
        on_fakes(AtmRuntime::load_in(Arc::new(environment), &ConfigValues::default()).unwrap());
    assert_eq!(runtime.config().state_dir(), dir.path());
    assert!(
        runtime
            .workspaces()
            .create(&workspace_named("work"))
            .unwrap()
    );
    assert!(dir.path().join("workspaces/work.conf").is_file());
    let record = atm_common::ServerRecord::parse(r#"{"pid": 42, "port": 7777}"#).unwrap();
    runtime.server_record().keep(&record).unwrap();
    assert_eq!(runtime.server_record().record(), Some(record));
    let key = atm_db::WatchKey {
        project: None,
        agent: atm_common::Actor::from("claude:A"),
    };
    let reminder = atm_common::review_watch::WatchReminder::new(CLOCK, Vec::new());
    ProjectRuntime::watch_store(&runtime).keep_reminder(&key, &reminder);
    for kept in ["server.json", "watches"] {
        assert!(dir.path().join(kept).exists(), "{kept}");
    }
    let refused = AtmRuntime::load_in(
        Arc::new(FakeEnvironment::default()),
        &ConfigValues::of(&[("workspaces.store", "cloud")]).unwrap(),
    );
    assert!(matches!(refused, Err(Error::Invalid(_))));
}

#[test]
fn a_project_opened_through_it_has_its_clock_and_environment() {
    let runtime = of_parts();
    let project = runtime.open_project(&memory(APP)).unwrap();
    assert_eq!(project.now(), CLOCK);
    assert_eq!(project.var("ATM_AGENT").as_deref(), Some("claude:x"));
    assert!(project.data().task(&tid("T-1")).unwrap().is_some());
    assert_eq!(runtime.clock().now(), CLOCK);
    assert_eq!(
        runtime.environment().var("ATM_AGENT").as_deref(),
        Some("claude:x")
    );
}

#[test]
fn a_projects_runtime_is_the_one_that_opened_it() {
    let project = of_parts().open_project(&memory(APP)).unwrap();
    assert_eq!(project.address(), Some(memory(APP)));
    let runtime = project.runtime();
    let listed: Vec<WorkspaceId> = runtime
        .listed_workspaces()
        .into_iter()
        .map(|w| w.id)
        .collect();
    assert_eq!(
        listed,
        [WorkspaceId::default_workspace(), workspace_named("work")]
    );
    assert_eq!(runtime.clock().now(), CLOCK);
    assert_eq!(
        runtime.environment().var("ATM_AGENT").as_deref(),
        Some("claude:x")
    );
    let again = runtime.open_project(&memory(APP)).unwrap();
    assert!(again.data().task(&tid("T-1")).unwrap().is_some());
}

#[test]
fn a_scheme_it_has_none_of_or_a_project_its_scheme_hasnt_is_refused() {
    let runtime = of_parts();
    let none = runtime.open_project(&memory("jira:ACME")).err().unwrap();
    assert_eq!(none.to_string(), "jira:ACME: atm opens no jira: projects");
    assert!(matches!(none, Error::Invalid(_)));
    let missing = runtime.open_project(&memory("memory:other"));
    assert!(matches!(missing, Err(Error::NotFound(_))));
    let files = on_fakes(AtmRuntime::new(
        AtmConfig::new("/s".into()),
        Arc::new(MemoryWorkspaceStore::new()),
    ));
    assert!(matches!(
        files.open_project(&memory(APP)),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn a_folders_project_is_opened_as_its_config_file_says() {
    let dir = TestDir::new();
    dir.with_file(
        &format!("app/{TASK_DIR}/tasks.json"),
        r#"{"tasks": [{"id": "T-1"}]}"#,
    );
    let runtime = of_parts();
    let folder = ProjectAddress::of_folder(&dir.path().join("app"));
    let project = runtime.open_project(&folder).unwrap();
    assert_eq!(project.root(), Some(dir.path().join("app").as_path()));
    assert_eq!(project.address(), Some(folder.clone()));
    assert_eq!(project.now(), CLOCK);
    dir.with_file(&format!("app/{TASK_DIR}/config"), "store = cloud\n");
    assert!(runtime.open_project(&folder).is_err());
}

#[test]
fn a_project_two_workspaces_list_is_one_project() {
    let runtime = of_parts();
    let workspaces = runtime.workspaces();
    let mut one = workspaces
        .default_workspace()
        .member(&project_named("p1"))
        .unwrap()
        .project()
        .unwrap();
    one.decide_with_archive(crate::Project::every_task_and_the_archive, |record, _| {
        record
            .tasks_mut()
            .push(serde_json::from_value::<Task>(json!({"id": "T-2", "name": "Two"})).unwrap());
        Ok(())
    })
    .unwrap();
    let other = workspaces
        .get(&workspace_named("work"))
        .unwrap()
        .member(&project_named("p1"))
        .unwrap();
    assert!(
        other
            .project()
            .unwrap()
            .data()
            .task(&tid("T-2"))
            .unwrap()
            .is_some()
    );
    assert_eq!(
        other
            .project_as_user()
            .unwrap()
            .actor()
            .map(atm_common::Actor::is_agent),
        Some(false),
        "the user, never the agent of the environment"
    );
}

#[test]
fn a_workspace_subscribes_to_each_project_it_can_open_and_its_reviews() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        &format!("{TASK_DIR}/tasks.json"),
        json!({"tasks": []}).to_string(),
    );
    std::fs::create_dir_all(dir.path().join(TASK_DIR).join("reviews")).unwrap();
    let runtime = MemoryRuntime::default()
        .listing_folder("default", "p1", dir.path())
        .runtime();
    also_listing(&runtime, "default", "gone-id", "memory:gone");
    let workspace = runtime.workspaces().default_workspace();
    let subscription = workspace.subscribe(Arc::new(|| {})).unwrap();
    drop(subscription);
}

#[test]
fn a_member_in_a_folder_acts_as_the_user_git_names() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        &format!("{TASK_DIR}/tasks.json"),
        json!({"tasks": []}).to_string(),
    );
    let runtime = MemoryRuntime::default()
        .listing_folder("default", "p1", dir.path())
        .runtime();
    let member = runtime
        .workspaces()
        .default_workspace()
        .member(&project_named("p1"))
        .unwrap();
    let actor = member.project_as_user().unwrap().actor().cloned();
    assert!(actor.is_some_and(|a| !a.is_agent()), "the user");
}

#[test]
fn a_workspace_lists_whether_each_memory_project_is_there() {
    let runtime = MemoryRuntime::of(app()).runtime();
    also_listing(&runtime, "default", "gone-id", "memory:gone");
    also_listing(&runtime, "default", "nowhere", "");
    let members = runtime.workspaces().default_workspace().members();
    let missing: Vec<(Option<&str>, bool)> = members
        .iter()
        .map(|m| (m.entry.id().map(ProjectId::as_str), m.missing))
        .collect();
    assert_eq!(
        missing,
        [
            (Some("p1"), false),
            (Some("gone-id"), true),
            (Some("nowhere"), true)
        ]
    );
    let gone = runtime
        .workspaces()
        .default_workspace()
        .member(&project_named("gone-id"));
    assert!(matches!(gone, Err(Error::NotFound(_))));
}
