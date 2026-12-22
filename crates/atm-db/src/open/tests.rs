//! A project's configuration, from a test's own folder: the defaults without a config file, the store a config file
//! names, the keys it has that atm doesn't know, and a config file atm can't work with refused. Each store's opener is
//! tested with its store.

use atm_common::project_config::{STORE_KEY, VCS_KEY};
use atm_common::{ConfigValues, Error, ProjectConfig, TASK_DIR};

use super::{
    CONFIG_FILE, StoreKind, config_path, default_config_text, project_config, read_config,
};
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

/// The configuration is read at the root it is given, never looked for elsewhere: a folder with no config file is
/// configured by the defaults, at the folder
#[test]
fn without_a_config_file_a_project_is_json_git_at_its_root() {
    let dir = TestDir::new();
    let config = project_config(dir.path()).unwrap();
    assert_eq!(config, ProjectConfig::default().at(dir.path()));
    assert_eq!(StoreKind::of(&config).unwrap(), StoreKind::JsonGit);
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
    let task_dir = with_config(&dir, "store = sidedb\nvcs = git\n");
    let config = project_config(dir.path()).unwrap();
    assert_eq!(
        (StoreKind::of(&config).unwrap(), config.root()),
        (StoreKind::Sidedb, Some(dir.path().to_path_buf()))
    );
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
    let refused = project_config(dir.path()).unwrap_err().to_string();
    assert!(
        refused.contains("config: the store \"cloud\" isn't one atm knows (json-git, sidedb)"),
        "{refused}"
    );
    assert_eq!(
        StoreKind::of(&of(&[(STORE_KEY, "cloud")]))
            .unwrap_err()
            .to_string(),
        "the store \"cloud\" isn't one atm knows (json-git, sidedb)"
    );
    assert_eq!(
        StoreKind::ALL.map(StoreKind::name),
        ["json-git", "sidedb"],
        "the names a configuration gives"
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

#[test]
fn a_settings_json_is_no_longer_read() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("settings.json"), r#"{"store": "cloud"}"#).unwrap();
    assert_eq!(read_config(&task_dir).unwrap(), ProjectConfig::default());
}
