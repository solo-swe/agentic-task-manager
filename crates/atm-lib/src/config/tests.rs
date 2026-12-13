//! atm's configuration, as values: loaded from parameters, variables and the config file in that order, a value atm
//! can't work with refused wherever it is named. Each test names its own state folder or config file (in a folder of
//! its own), so none reads the user's.

use atm_common::{ConfigValues, Error, FakeEnvironment};

use super::AtmConfig;
use atm_common::test_dir::TestDir;

fn load(vars: &[(&str, &str)], parameters: &[(&str, &str)]) -> atm_common::Result<AtmConfig> {
    AtmConfig::load_in(
        &FakeEnvironment::of(vars),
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
    assert_eq!(given.unwrap(), AtmConfig::new(dir.path().to_path_buf()));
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
