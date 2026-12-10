//! Opening a project's store from a test's own folder: the defaults without a config file, the store a config file
//! names, the keys it has that atm doesn't know, and a config file atm can't work with refused.

use atm_common::{Error, TASK_DIR};

use super::{CONFIG_FILE, ProjectConfig, config_path, default_config_text, open, read_config};
use atm_common::test_dir::TestDir;

/// A project folder in `dir` whose config file says `text`; its task folder
fn with_config(dir: &TestDir, text: &str) -> std::path::PathBuf {
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join(CONFIG_FILE), text).unwrap();
    task_dir
}

#[test]
fn without_a_config_file_a_project_is_json_git_on_git() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    let opened = open(dir.path(), false).unwrap();
    assert_eq!(opened.config, ProjectConfig::default());
    assert_eq!(opened.root, dir.path());
    assert_eq!(
        config_path(dir.path()),
        dir.path().join(TASK_DIR).join(CONFIG_FILE)
    );
}

#[test]
fn the_default_config_file_says_the_defaults() {
    let dir = TestDir::new();
    let task_dir = with_config(&dir, &default_config_text());
    assert_eq!(read_config(&task_dir).unwrap(), ProjectConfig::default());
}

#[test]
fn the_config_file_names_the_store_and_one_atm_doesnt_know_is_refused() {
    let dir = TestDir::new();
    let task_dir = with_config(&dir, "store = json-git\nvcs = git\n");
    assert!(open(dir.path(), true).is_ok());
    with_config(&dir, "store =\nvcs = svn\nfuture.key = x\nstor = typo\n");
    assert_eq!(
        read_config(&task_dir).unwrap(),
        ProjectConfig {
            store: "json-git".into(),
            vcs: "svn".into(),
            unknown_keys: vec!["future.key".into(), "stor".into()],
        },
        "an empty value is the default; the vcs is atm-vcs's to judge; the keys atm doesn't know kept by name"
    );
    with_config(&dir, "store = cloud\n");
    let refused = open(dir.path(), false).err().unwrap().to_string();
    assert!(
        refused.contains("config: the store \"cloud\" isn't one atm knows (json-git)"),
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
