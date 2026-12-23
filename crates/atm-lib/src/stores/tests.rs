//! The stores this atm registers, on the git it is given (a scripted one here), and the key a configuration names.

use std::sync::Arc;

use atm_common::project_config::STORE_KEY;
use atm_common::test_dir::TestDir;
use atm_common::{ConfigValues, ProjectConfig};
use atm_db::StoreRegistry;
use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use super::{DEFAULT_STORE, register_known_stores, store_key};

fn registry() -> StoreRegistry {
    let git = Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>);
    register_known_stores(StoreRegistry::default(), &git)
}

#[test]
fn jsongit_sidedb_and_the_local_record_are_registered() {
    let registry = registry();
    assert_eq!(registry.keys().collect::<Vec<_>>(), ["json-git", "sidedb"]);
    // Each refuses a configuration that says no root, before reading anything
    for key in ["json-git", "sidedb"] {
        let refused = registry
            .open_store(key, &ProjectConfig::default())
            .err()
            .unwrap();
        assert!(
            refused.to_string().contains("says no root"),
            "{key}: {refused}"
        );
    }
    let refused = registry
        .open_local_record(&ProjectConfig::default())
        .err()
        .unwrap();
    assert!(refused.to_string().contains("says no root"), "{refused}");
}

/// jsongit's store and local record open a folder's project on the git they were registered with
#[test]
fn jsongits_store_and_local_record_open_on_the_git_given() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("tasks.json"), r#"{"tasks": [{"id": "T-1"}]}"#).unwrap();
    let config = ProjectConfig::default().at(dir.path());
    let registry = registry();
    let store = registry.open_store("json-git", &config).unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 1);
    assert!(registry.open_local_record(&config).is_ok());
}

#[test]
fn a_configuration_naming_no_store_names_jsongit() {
    assert_eq!(store_key(&ProjectConfig::default()), DEFAULT_STORE);
    assert_eq!(DEFAULT_STORE, "json-git");
    let sidedb = ProjectConfig::of(ConfigValues::of(&[(STORE_KEY, "sidedb")]).unwrap());
    assert_eq!(store_key(&sidedb), "sidedb");
}
