//! Opening a project's store from a test's own folder: the defaults without a settings file, the store a settings file
//! names, and a settings file atm can't work with refused.

use atm_common::{Error, TASK_DIR};

use super::{ProjectSettings, SETTINGS_FILE, open, read_settings, settings_path};
use crate::test_dir::TestDir;

#[test]
fn without_a_settings_file_a_project_is_json_git_on_git() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    let opened = open(dir.path(), false).unwrap();
    assert_eq!(opened.settings, ProjectSettings::default());
    assert_eq!(opened.root, dir.path());
    assert_eq!(
        settings_path(dir.path()),
        dir.path().join(TASK_DIR).join(SETTINGS_FILE)
    );
}

#[test]
fn the_settings_file_names_the_store_and_one_atm_doesnt_know_is_refused() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(
        task_dir.join(SETTINGS_FILE),
        r#"{"store": "json-git", "vcs": "git"}"#,
    )
    .unwrap();
    assert!(open(dir.path(), true).is_ok());
    std::fs::write(
        task_dir.join(SETTINGS_FILE),
        r#"{"store": null, "vcs": "svn"}"#,
    )
    .unwrap();
    assert_eq!(
        read_settings(&task_dir).unwrap(),
        ProjectSettings {
            store: "json-git".into(),
            vcs: "svn".into()
        },
        "a null is the default; the vcs is atm-vcs's to judge"
    );
    std::fs::write(task_dir.join(SETTINGS_FILE), r#"{"store": "cloud"}"#).unwrap();
    let refused = open(dir.path(), false).err().unwrap().to_string();
    assert!(
        refused.contains("isn't one atm knows (json-git)"),
        "{refused}"
    );
    for bad in ["[1]", "{\"store\": 3}", "{\"vcs\": \"\"}", "not json"] {
        std::fs::write(task_dir.join(SETTINGS_FILE), bad).unwrap();
        assert!(
            matches!(read_settings(&task_dir), Err(Error::Invalid(_))),
            "{bad}"
        );
    }
}

#[test]
fn a_settings_file_that_isnt_a_plain_file_or_is_too_large_is_refused_unread() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(TASK_DIR);
    std::fs::create_dir_all(task_dir.join(SETTINGS_FILE)).unwrap();
    let folder = read_settings(&task_dir).unwrap_err().to_string();
    assert!(folder.contains("not a plain file"), "{folder}");
    std::fs::remove_dir(task_dir.join(SETTINGS_FILE)).unwrap();
    std::fs::write(task_dir.join(SETTINGS_FILE), " ".repeat(64 * 1024 + 1)).unwrap();
    let large = read_settings(&task_dir).unwrap_err().to_string();
    assert!(large.contains("too large"), "{large}");
}
