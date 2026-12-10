//! One running atm: built from its configuration or of parts, and what it opens (workspaces, and their projects by
//! address) given its state folder, clock and environment. Its projects are in memory, but for the `file` scheme's,
//! in a folder of the test's own; nothing reads or writes the user's.

use std::sync::Arc;

use atm_common::{
    ConfigValues, Error, FakeEnvironment, FixedClock, ProjectAddress, ProjectEntry, ProjectId,
    TASK_DIR, Task, WorkspaceId,
};
use atm_db::{MemoryStore, MemoryWorkspaceStore};
use serde_json::{Map, json};

use super::AtmRuntime;
use crate::AtmConfig;
use crate::schemes::{MemoryProject, MemoryScheme};
use atm_common::test_dir::TestDir;

const AT: &str = "2026-12-10T00:00:00Z";

fn memory(address: &str) -> ProjectAddress {
    ProjectAddress::parse(address).unwrap()
}

/// `id` as a workspace's ID, which a test gives as a valid one
fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

/// `id` as a project's ID, which a test gives as a valid one
fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

/// A project in memory with one task, `T-1`
fn app() -> MemoryProject {
    let task = Task::from_value(json!({"id": "T-1", "name": "One"})).unwrap();
    MemoryProject::new(MemoryStore::new(vec![task], Vec::new(), &Map::new()).unwrap())
}

/// A runtime of parts: workspaces in memory, `default` and `work` both listing `memory:app` as `app-id`, on a fixed
/// clock in an environment of one variable
fn of_parts() -> AtmRuntime {
    let entry = || vec![ProjectEntry::new("app-id", "app", "memory:app", AT)];
    let store = MemoryWorkspaceStore::new()
        .with_projects(&WorkspaceId::default_workspace(), entry())
        .with_projects(&workspace_named("work"), entry());
    AtmRuntime::new(
        AtmConfig::new("/nonexistent/atm-state".into()),
        Arc::new(store),
    )
    .with_clock(Arc::new(FixedClock::at(1_000)))
    .with_environment(Arc::new(FakeEnvironment::of(&[("ATM_AGENT", "claude:x")])))
    .with_scheme(Arc::new(MemoryScheme::default().with("app", app())))
}

#[test]
fn a_real_runs_workspaces_are_kept_in_files_in_its_state_folder() {
    let dir = TestDir::new();
    let environment = FakeEnvironment::of(&[("ATM_STATE_DIR", dir.path().to_str().unwrap())]);
    let runtime = AtmRuntime::load_in(Arc::new(environment), &ConfigValues::default()).unwrap();
    assert_eq!(runtime.config().state_dir(), dir.path());
    assert!(
        runtime
            .workspaces()
            .create(&workspace_named("work"))
            .unwrap()
    );
    assert!(dir.path().join("workspaces/work.json").is_file());
    // What loading refuses, it refuses
    let refused = AtmRuntime::load_in(
        Arc::new(FakeEnvironment::default()),
        &ConfigValues::of(&[("workspaces.store", "cloud")]).unwrap(),
    );
    assert!(matches!(refused, Err(Error::Invalid(_))));
}

#[test]
fn a_project_opened_through_it_has_its_state_folder_clock_and_environment() {
    let runtime = of_parts();
    for tolerant in [false, true] {
        let project = runtime
            .open_project(&memory("memory:app"), tolerant)
            .unwrap();
        assert_eq!(
            project.state_dir(),
            std::path::Path::new("/nonexistent/atm-state")
        );
        assert_eq!(project.now(), 1_000);
        assert_eq!(project.var("ATM_AGENT").as_deref(), Some("claude:x"));
        assert!(project.store().get_task("T-1").unwrap().is_some());
    }
    assert_eq!(runtime.clock().now(), 1_000);
    assert_eq!(
        runtime.environment().var("ATM_AGENT").as_deref(),
        Some("claude:x")
    );
}

/// The runtime a project runs in: the one that opened it, its workspaces and where it found it; on the project's
/// clock and in its environment
#[test]
fn a_projects_runtime_is_the_one_that_opened_it() {
    let project = of_parts()
        .open_project(&memory("memory:app"), false)
        .unwrap()
        .with_clock(Arc::new(FixedClock::at(2_000)));
    assert_eq!(project.address(), Some(memory("memory:app")));
    let runtime = AtmRuntime::of_project(&project);
    assert_eq!(
        runtime.workspaces().ids(),
        [WorkspaceId::default_workspace(), workspace_named("work")]
    );
    assert_eq!(runtime.clock().now(), 2_000);
    assert_eq!(
        runtime.environment().var("ATM_AGENT").as_deref(),
        Some("claude:x")
    );
}

/// A project no runtime opened runs in the atm of its state folder: its workspaces in files there, its clock and
/// environment; it is where its root folder is
#[test]
fn a_project_no_runtime_opened_runs_in_its_state_folders_atm() {
    let dir = TestDir::new();
    let environment = FakeEnvironment::of(&[("ATM_STATE_DIR", dir.path().to_str().unwrap())]);
    let project = crate::Project::new(Box::new(
        MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap(),
    ))
    .with_environment(Arc::new(environment))
    .with_clock(Arc::new(FixedClock::at(3_000)));
    assert_eq!(project.address(), None, "a store given directly is nowhere");
    assert_eq!(project.state_dir(), dir.path());
    let runtime = AtmRuntime::of_project(&project);
    assert_eq!(runtime.config().state_dir(), dir.path());
    assert_eq!(runtime.clock().now(), 3_000);
    assert!(
        runtime
            .workspaces()
            .create(&workspace_named("work"))
            .unwrap()
    );
    assert!(dir.path().join("workspaces/work.json").is_file());
}

#[test]
fn a_scheme_it_has_none_of_or_a_project_its_scheme_hasnt_is_refused() {
    let runtime = of_parts();
    let none = runtime
        .open_project(&memory("jira:ACME"), false)
        .err()
        .unwrap();
    assert_eq!(none.to_string(), "jira:ACME: atm opens no jira: projects");
    assert!(matches!(none, Error::Invalid(_)));
    let missing = runtime.open_project(&memory("memory:other"), false);
    assert!(matches!(missing, Err(Error::NotFound(_))));
    // A runtime of the real parts opens folders only
    let files = AtmRuntime::new(
        AtmConfig::new("/s".into()),
        Arc::new(MemoryWorkspaceStore::new()),
    );
    assert!(matches!(
        files.open_project(&memory("memory:app"), false),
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
    let project = runtime.open_project(&folder, false).unwrap();
    assert_eq!(project.root(), Some(dir.path().join("app").as_path()));
    assert_eq!(project.address(), Some(folder.clone()));
    assert_eq!(project.now(), 1_000);
    // What opening a folder refuses is refused through it too
    dir.with_file(&format!("app/{TASK_DIR}/config"), "store = cloud\n");
    assert!(runtime.open_project(&folder, false).is_err());
}

/// Two workspaces listing one address open one project: what is written through one is read through the other
#[test]
fn a_project_two_workspaces_list_is_one_project() {
    let runtime = of_parts();
    let workspaces = runtime.workspaces();
    let mut one = workspaces
        .default_workspace()
        .member(&project_named("app-id"))
        .unwrap()
        .project()
        .unwrap();
    one.change(|work| {
        work.tasks()
            .push(Task::from_value(json!({"id": "T-2", "name": "Two"})).unwrap());
        Ok(())
    })
    .unwrap();
    let other = workspaces
        .get(&workspace_named("work"))
        .unwrap()
        .member(&project_named("app-id"))
        .unwrap();
    assert!(
        other
            .project()
            .unwrap()
            .store()
            .get_task("T-2")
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

/// A memory project is missing when its scheme can't open it; one that is there is listed as there
#[test]
fn a_workspace_lists_whether_each_memory_project_is_there() {
    let store = MemoryWorkspaceStore::new().with_projects(
        &WorkspaceId::default_workspace(),
        vec![
            ProjectEntry::new("app-id", "app", "memory:app", AT),
            ProjectEntry::new("gone-id", "gone", "memory:gone", AT),
        ],
    );
    let runtime = AtmRuntime::new(AtmConfig::new("/s".into()), Arc::new(store))
        .with_scheme(Arc::new(MemoryScheme::default().with("app", app())));
    let members = runtime.workspaces().default_workspace().members();
    let missing: Vec<(Option<&str>, bool)> =
        members.iter().map(|m| (m.entry.id(), m.missing)).collect();
    assert_eq!(missing, [(Some("app-id"), false), (Some("gone-id"), true)]);
    let gone = runtime
        .workspaces()
        .default_workspace()
        .member(&project_named("gone-id"));
    assert!(matches!(gone, Err(Error::NotFound(_))));
}
