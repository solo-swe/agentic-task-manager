//! A project's configuration and store, from a test's own folder: the defaults without a config file, the store a
//! config file names, the keys it has that atm doesn't know, a config file atm can't work with refused, and the store
//! built of a configuration.

use atm_common::project_config::{STORE_KEY, VCS_KEY};
use atm_common::{Collection, ConfigValues, Error, ProjectConfig, TASK_DIR};

use super::{
    CONFIG_FILE, StoreKind, config_path, default_config_text, folder_config, open_local_record,
    open_store, read_config,
};
use crate::test_support::outside_git;
use atm_common::test_dir::TestDir;

/// A project folder in `dir` whose config file says `text`; its task folder
fn with_config(dir: &TestDir, text: &str) -> std::path::PathBuf {
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join(CONFIG_FILE), text).unwrap();
    task_dir
}

fn of(pairs: &[(&str, &str)]) -> ProjectConfig {
    ProjectConfig::of(ConfigValues::of(pairs).unwrap())
}

#[test]
fn without_a_config_file_a_project_in_a_folder_is_json_git_at_its_root() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR).join("sub")).unwrap();
    let config = folder_config(&dir.path().join(TASK_DIR).join("sub"), &outside_git()).unwrap();
    assert_eq!(config, ProjectConfig::default().at(dir.path()));
    assert_eq!(StoreKind::of(&config).unwrap(), StoreKind::JsonGit);
    assert_eq!(
        config_path(dir.path()),
        dir.path().join(TASK_DIR).join(CONFIG_FILE)
    );
    assert!(open_store(&config, Collection::Tasks, false, &outside_git()).is_ok());
    assert!(open_store(&config, Collection::Tasks, true, &outside_git()).is_ok());
}

/// A store opens on a collection (ADR-019): the inbox's is `inbox.json`, empty without one
#[test]
fn a_store_opens_on_the_collection_asked_for() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    std::fs::write(
        dir.path().join(TASK_DIR).join("tasks.json"),
        r#"{"tasks": [{"id": "T-1"}]}"#,
    )
    .unwrap();
    let config = folder_config(dir.path(), &outside_git()).unwrap();
    let tasks = open_store(&config, Collection::Tasks, false, &outside_git()).unwrap();
    assert_eq!(tasks.list_tasks().unwrap().len(), 1);
    let inbox = open_store(&config, Collection::Inbox, false, &outside_git()).unwrap();
    assert_eq!(inbox.list_tasks().unwrap().len(), 0);
    assert_eq!(inbox.vocabulary().unwrap().collection, Collection::Inbox);
}

#[test]
fn the_default_config_file_says_the_defaults() {
    let dir = TestDir::new();
    let task_dir = with_config(&dir, &default_config_text());
    let config = read_config(&task_dir).unwrap();
    assert_eq!(config.get(STORE_KEY), Some("json-git"));
    assert_eq!(config.get(VCS_KEY), Some("git"));
    assert_eq!(config.unknown_keys(), Vec::<String>::new());
}

#[test]
fn the_config_file_names_the_store_and_one_atm_doesnt_know_is_refused() {
    let dir = TestDir::new();
    let task_dir = with_config(&dir, "store = json-git\nvcs = git\n");
    assert!(folder_config(dir.path(), &outside_git()).is_ok());
    with_config(&dir, "store =\nvcs = svn\nfuture.key = x\nstor = typo\n");
    let config = read_config(&task_dir).unwrap();
    assert_eq!(
        (
            StoreKind::of(&config).unwrap(),
            config.get(VCS_KEY),
            config.unknown_keys()
        ),
        (
            StoreKind::JsonGit,
            Some("svn"),
            vec!["future.key".to_string(), "stor".into()]
        ),
        "an empty value is the default; the vcs is atm-vcs's to judge; the keys atm doesn't know kept by name"
    );
    with_config(&dir, "store = cloud\n");
    let refused = folder_config(dir.path(), &outside_git())
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("config: the store \"cloud\" isn't one atm knows (json-git, sidedb)"),
        "{refused}"
    );
    for bad in ["not a line", "store = a\nstore = b", "Store = x"] {
        with_config(&dir, bad);
        let error = read_config(&task_dir).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{bad}");
        assert!(error.to_string().contains("line "), "{bad}: {error}");
    }
}

#[test]
fn a_config_file_that_isnt_a_plain_file_or_is_too_large_is_refused_unread() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(task_dir.join(CONFIG_FILE)).unwrap();
    let folder = read_config(&task_dir).unwrap_err().to_string();
    assert!(folder.contains("not a plain file"), "{folder}");
    std::fs::remove_dir(task_dir.join(CONFIG_FILE)).unwrap();
    std::fs::write(task_dir.join(CONFIG_FILE), " ".repeat(64 * 1024 + 1)).unwrap();
    let large = read_config(&task_dir).unwrap_err().to_string();
    assert!(large.contains("too large"), "{large}");
}

#[test]
fn a_settings_json_is_no_longer_read() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("settings.json"), r#"{"store": "cloud"}"#).unwrap();
    assert_eq!(read_config(&task_dir).unwrap(), ProjectConfig::default());
}

/// The store a configuration names: refused for a store atm doesn't know, or a json-git one nowhere; a folder holding
/// no project is configured by the defaults, at the folder, and its store opens, finding no task file when it is read
#[test]
fn a_store_is_built_of_its_configuration_or_refused() {
    let unknown = open_store(
        &of(&[(STORE_KEY, "cloud")]),
        Collection::Tasks,
        false,
        &outside_git(),
    )
    .err()
    .unwrap();
    assert_eq!(
        unknown.to_string(),
        "the store \"cloud\" isn't one atm knows (json-git, sidedb)"
    );
    let nowhere = open_store(
        &ProjectConfig::default(),
        Collection::Tasks,
        false,
        &outside_git(),
    )
    .err()
    .unwrap();
    assert_eq!(
        nowhere.to_string(),
        "the configuration of a store `json-git` says no root"
    );
    let dir = TestDir::new();
    let config = folder_config(dir.path(), &outside_git()).unwrap();
    assert_eq!(config, ProjectConfig::default().at(dir.path()));
    let store = open_store(&config, Collection::Tasks, false, &outside_git()).unwrap();
    assert!(store.record().is_err(), "no task file there");
    assert_eq!(
        StoreKind::ALL.map(StoreKind::name),
        ["json-git", "sidedb"],
        "the names a configuration gives"
    );
}

/// `store = sidedb` opens the sidedb store on the clone's database (ADR-017), its inbox the files beside, and its
/// claims the local record the JSON store's are; refused outside a git repository, where sidedb has no clone
#[test]
fn a_sidedb_store_is_opened_in_its_clone_and_its_inbox_beside() {
    let dir = TestDir::new();
    let task_dir = with_config(&dir, "store = sidedb\nstore.database = tasks\n");
    let config = read_config(&task_dir).unwrap().at(dir.path());
    assert_eq!(StoreKind::of(&config).unwrap(), StoreKind::Sidedb);
    assert_eq!(config.unknown_keys(), Vec::<String>::new());
    let outside = open_store(&config, Collection::Tasks, false, &outside_git())
        .err()
        .unwrap()
        .to_string();
    assert!(outside.contains("the sidedb store"), "{outside}");
    let inbox = open_store(&config, Collection::Inbox, true, &outside_git()).unwrap();
    assert_eq!(
        inbox.list_tasks().unwrap().len(),
        0,
        "the inbox's own file, none yet"
    );
    assert!(open_local_record(&config, &outside_git()).is_ok());
    let nowhere = open_store(
        &of(&[(STORE_KEY, "sidedb")]),
        Collection::Tasks,
        false,
        &outside_git(),
    )
    .err()
    .unwrap();
    assert_eq!(
        nowhere.to_string(),
        "the configuration of a store `sidedb` says no root"
    );
}

/// The local record a configuration names (ATM-1079): refused as its store is, and the JSON store's claims store at a
/// folder, empty while there is none
#[test]
fn a_local_record_is_built_of_its_configuration_or_refused() {
    let refused = |config: &ProjectConfig| {
        open_local_record(config, &outside_git())
            .err()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        refused(&of(&[(STORE_KEY, "cloud")])),
        "the store \"cloud\" isn't one atm knows (json-git, sidedb)"
    );
    assert_eq!(
        refused(&ProjectConfig::default()),
        "the configuration of a store `json-git` says no root"
    );
    let dir = TestDir::new();
    let config = folder_config(dir.path(), &outside_git()).unwrap();
    let local = open_local_record(&config, &outside_git()).unwrap();
    assert_eq!(local.read(), atm_common::CoordinationRecord::default());
}
