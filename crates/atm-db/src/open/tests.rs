//! A project's configuration, from a test's own folder: the defaults without a config file, the store a config file
//! names, the keys it has that atm doesn't know, and a config file atm can't work with refused. Which store a key opens
//! is the registry's ([`crate::StoreRegistry`]); each store's opener is tested with its store.

use atm_common::project_config::{STORE_KEY, VCS_KEY};
use atm_common::{Error, ProjectConfig, TASK_DIR};

use super::{
    CONFIG_FILE, config_path, project_config, read_config, with_values, write_config_values,
};
use atm_common::test_dir::TestDir;

/// A project folder in `dir` whose config file says `text`; its task folder
fn with_config(dir: &TestDir, text: &str) -> std::path::PathBuf {
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join(CONFIG_FILE), text).unwrap();
    task_dir
}

/// The configuration is read at the root it is given, never looked for elsewhere: a folder with no config file is
/// configured by the defaults, at the folder
#[test]
fn without_a_config_file_a_project_has_the_defaults_at_its_root() {
    let dir = TestDir::new();
    let config = project_config(dir.path()).unwrap();
    assert_eq!(config, ProjectConfig::default().at(dir.path()));
    assert_eq!(config.get(STORE_KEY), None);
    assert_eq!(
        config_path(dir.path()),
        dir.path().join(TASK_DIR).join(CONFIG_FILE)
    );
    // A config file above the root isn't the project's
    let inner = dir.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    with_config(&dir, "store = sidedb\n");
    assert_eq!(
        project_config(&inner).unwrap(),
        ProjectConfig::default().at(&inner)
    );
}

#[test]
fn the_config_file_names_the_store_and_its_keys_are_kept_as_given() {
    let dir = TestDir::new();
    let task_dir = with_config(&dir, "store = sidedb\nvcs = git\n");
    let config = project_config(dir.path()).unwrap();
    assert_eq!(
        (config.get(STORE_KEY), config.root()),
        (Some("sidedb"), Some(dir.path().to_path_buf()))
    );
    with_config(&dir, "store =\nvcs = svn\nfuture.key = x\nstor = typo\n");
    let config = read_config(&task_dir).unwrap();
    assert_eq!(
        (
            config.get(STORE_KEY),
            config.get(VCS_KEY),
            config.unknown_keys()
        ),
        (
            None,
            Some("svn"),
            vec!["future.key".to_string(), "stor".into()]
        ),
        "an empty value is none; the vcs is atm-vcs's to judge; the keys atm doesn't know kept by name"
    );
    // A store no implementation is registered under is the registry's to refuse, when the project is opened
    with_config(&dir, "store = cloud\n");
    assert_eq!(
        project_config(dir.path()).unwrap().get(STORE_KEY),
        Some("cloud")
    );
    for bad in ["not a line", "store = a\nstore = b", "Store = x"] {
        with_config(&dir, bad);
        let error = read_config(&task_dir).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{bad}");
        assert!(error.to_string().contains("line "), "{bad}: {error}");
    }
}

/// A project whose task folder is linked elsewhere is refused before its config file is read (I6)
#[cfg(unix)]
#[test]
fn a_task_folder_linked_elsewhere_is_refused() {
    let dir = TestDir::new();
    let elsewhere = TestDir::new();
    std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(TASK_DIR)).unwrap();
    assert!(project_config(dir.path()).is_err());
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

/// Setting keys (`atm db convert`, ATM-1086): a key's line replaced in place, a key the file hasn't added at the end,
/// every other line and comment kept; an empty file, or none, gets the keys alone
#[test]
fn values_are_set_in_place_or_added_keeping_every_other_line() {
    let set = [("store", "sidedb"), ("reviews", "sidedb")];
    assert_eq!(
        with_values("# the store\nstore = json-git\nvcs = git\n", &set),
        "# the store\nstore = sidedb\nvcs = git\nreviews = sidedb\n"
    );
    assert_eq!(
        with_values("reviews=folder\n# store = old\n", &set),
        "reviews = sidedb\n# store = old\nstore = sidedb\n"
    );
    assert_eq!(with_values("", &set), "store = sidedb\nreviews = sidedb\n");
    let dir = TestDir::new();
    assert!(write_config_values(dir.path(), &set).unwrap(), "made");
    let config = read_config(&dir.path().join(TASK_DIR)).unwrap();
    assert_eq!(config.get(STORE_KEY), Some("sidedb"));
    assert!(
        !write_config_values(dir.path(), &set).unwrap(),
        "said already: unchanged"
    );
    assert!(write_config_values(dir.path(), &[("store", "json-git")]).unwrap());
    assert_eq!(
        std::fs::read_to_string(config_path(dir.path())).unwrap(),
        "store = json-git\nreviews = sidedb\n"
    );
}

#[test]
fn a_settings_json_is_no_longer_read() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("settings.json"), r#"{"store": "cloud"}"#).unwrap();
    assert_eq!(read_config(&task_dir).unwrap(), ProjectConfig::default());
}
