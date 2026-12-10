//! atm's configuration: loaded from parameters, variables and the config file in that order, built of given parts,
//! and what a project or a workspace opened through it is given. Each test names its own state folder or config file
//! (in a folder of its own), so none reads or writes the user's.

use std::sync::Arc;

use atm_common::{
    ConfigValues, Error, FakeEnvironment, FixedClock, ProjectEntry, TASK_DIR, WorkspaceId,
};
use atm_db::MemoryWorkspaceStore;

use super::AtmConfig;
use crate::test_dir::TestDir;

fn load(vars: &[(&str, &str)], parameters: &[(&str, &str)]) -> atm_common::Result<AtmConfig> {
    AtmConfig::load_in(
        Arc::new(FakeEnvironment::of(vars)),
        &ConfigValues::of(parameters).unwrap(),
    )
}

#[test]
fn the_state_folder_is_the_parameters_else_the_variables_else_the_files() {
    let dir = TestDir::new();
    let file = dir.with_file("conf/config", "state.dir = from-file\n");
    let config = ("ATM_CONFIG", file.to_str().unwrap());
    let variable = dir.path().join("from-variable");
    let variable = ("ATM_STATE_DIR", variable.to_str().unwrap());
    let parameter = dir.path().join("from-parameter");
    let parameter = ("state.dir", parameter.to_str().unwrap());
    let state = |vars: &[(&str, &str)], parameters: &[(&str, &str)]| {
        load(vars, parameters).unwrap().state_dir().to_path_buf()
    };
    assert_eq!(
        state(&[config, variable], &[parameter]),
        dir.path().join("from-parameter")
    );
    assert_eq!(
        state(&[config, variable], &[]),
        dir.path().join("from-variable")
    );
    assert_eq!(state(&[config], &[]), dir.path().join("conf/from-file"));
}

#[test]
fn the_workspaces_are_kept_in_files_in_the_state_folder() {
    let dir = TestDir::new();
    let state = dir.path().to_str().unwrap();
    let config = load(
        &[("ATM_STATE_DIR", state)],
        &[("workspaces.store", "files")],
    )
    .unwrap();
    assert!(config.workspaces().create("work").unwrap());
    assert!(dir.path().join("workspaces/work.json").is_file());
}

#[test]
fn a_workspace_store_atm_doesnt_have_is_refused_wherever_it_is_named() {
    let dir = TestDir::new();
    let state = ("ATM_STATE_DIR", dir.path().to_str().unwrap());
    let file = dir.with_file("config", "workspaces.store = cloud\n");
    let in_file = ("ATM_CONFIG", file.to_str().unwrap());
    for (vars, parameters, refused) in [
        (vec![state], vec![("workspaces.store", "sqlite")], "sqlite"),
        (
            vec![state, ("ATM_WORKSPACES_STORE", "sqlite")],
            vec![],
            "sqlite",
        ),
        (vec![state, in_file], vec![], "cloud"),
    ] {
        let Err(Error::Invalid(why)) = load(&vars, &parameters) else {
            panic!("{vars:?} {parameters:?}: not refused");
        };
        assert_eq!(
            why,
            format!("workspaces.store = {refused}: atm keeps workspaces in files only")
        );
    }
    // The parameter first: it overrides what the environment says
    let given = load(
        &[state, ("ATM_WORKSPACES_STORE", "sqlite")],
        &[("workspaces.store", "files")],
    );
    assert!(given.is_ok());
}

#[test]
fn a_config_file_that_cant_be_read_is_refused() {
    let dir = TestDir::new();
    let file = dir.with_file("config", "not a line\n");
    let refused = load(
        &[
            ("ATM_CONFIG", file.to_str().unwrap()),
            ("ATM_STATE_DIR", "/s"),
        ],
        &[],
    );
    assert!(matches!(refused, Err(Error::Invalid(why)) if why.contains("line 1")));
}

/// A configuration of parts: workspaces in memory listing `app`, a project in the test's folder, a fixed clock, an
/// environment of one variable
fn of_parts(dir: &TestDir) -> AtmConfig {
    dir.with_file(
        &format!("app/{TASK_DIR}/tasks.json"),
        r#"{"meta": {"id": "app-id", "project": "app"}, "tasks": []}"#,
    );
    let entry = ProjectEntry::new(
        "app-id",
        "app",
        dir.path().join("app").to_str().unwrap(),
        "2026-12-10T00:00:00Z",
    );
    let store =
        MemoryWorkspaceStore::new().with_projects(&WorkspaceId::default_workspace(), vec![entry]);
    AtmConfig::new(dir.path().join("state"), Arc::new(store))
        .with_clock(Arc::new(FixedClock::at(1_000)))
        .with_environment(Arc::new(FakeEnvironment::of(&[("ATM_AGENT", "claude:x")])))
}

#[test]
fn a_project_opened_through_it_has_its_state_folder_clock_and_environment() {
    let dir = TestDir::new();
    let config = of_parts(&dir);
    for project in [
        config.open_project(&dir.path().join("app")).unwrap(),
        config
            .open_project_tolerant(&dir.path().join("app"))
            .unwrap(),
    ] {
        assert_eq!(project.state_dir(), dir.path().join("state"));
        assert_eq!(project.now(), 1_000);
        assert_eq!(project.var("ATM_AGENT").as_deref(), Some("claude:x"));
    }
    assert_eq!(config.clock().now(), 1_000);
    // What opening refuses is refused through it too
    dir.with_file(&format!("app/{TASK_DIR}/settings.json"), r#"{"store": "cloud"}"#);
    assert!(config.open_project(&dir.path().join("app")).is_err());
}

#[test]
fn a_workspaces_projects_are_opened_through_it() {
    let dir = TestDir::new();
    let config = of_parts(&dir);
    let member = config
        .workspaces()
        .default_workspace()
        .member("app-id")
        .unwrap();
    for project in [member.project().unwrap(), member.project_as_user().unwrap()] {
        assert_eq!(project.state_dir(), dir.path().join("state"));
        assert_eq!(project.now(), 1_000);
    }
    assert!(!dir.path().join("state").exists(), "nothing written there");
}
