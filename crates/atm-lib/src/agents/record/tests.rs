//! The record of what install wrote, in a test's own state folder: written by path and read back, an entry replaced at
//! its path, a key it doesn't know kept, a record that can't be read, or an entry without a path, left out, and an
//! earlier atm's JSON record moved.

use super::super::tests::folders;
use super::super::{SKILLS, SkillCopy, SkillFolder, SkillScope};
use super::{RecordedSkill, SkillRecord};
use atm_common::test_dir::TestDir;

fn entry(path: &str, version: &str) -> RecordedSkill {
    RecordedSkill::new(
        path,
        SkillFolder::named("claude").unwrap(),
        &SKILLS[0],
        SkillCopy::Link,
        SkillScope::User,
        version,
    )
}

fn stored(dir: &TestDir) -> String {
    std::fs::read_to_string(dir.path().join("state/agents.conf")).unwrap()
}

#[test]
fn an_entry_is_written_by_path_with_its_keys_and_read_back() {
    let dir = TestDir::new();
    let f = folders(&dir);
    let mut record = SkillRecord::default();
    record.put(entry("/h/b", "1.0"));
    record.put(entry("/h/a", "1.0"));
    record.clone().write(&f).unwrap();
    let skill = SKILLS[0].name;
    assert_eq!(
        stored(&dir),
        format!(
            "installed.0 = /h/a\ninstalled.0.harness = claude\ninstalled.0.how = link\ninstalled.0.scope = user\n\
             installed.0.skill = {skill}\ninstalled.0.version = 1.0\n\
             installed.1 = /h/b\ninstalled.1.harness = claude\ninstalled.1.how = link\ninstalled.1.scope = user\n\
             installed.1.skill = {skill}\ninstalled.1.version = 1.0\n"
        ),
        "by path"
    );
    let read = SkillRecord::read(&f);
    let a = read.at("/h/a").unwrap();
    assert_eq!(
        (a.path(), a.folder(), a.scope(), a.version()),
        ("/h/a", Some("claude"), Some("user"), Some("1.0"))
    );
    assert_eq!(read.at("/h/z"), None);
}

#[test]
fn an_entry_put_at_a_recorded_path_replaces_the_one_there() {
    let mut record = SkillRecord::of(vec![entry("/h/a", "0.9")]);
    record.put(entry("/h/a", "1.0"));
    let entries = record.into_entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].version(), Some("1.0"));
}

#[test]
fn a_key_this_atm_doesnt_know_is_kept_and_an_entry_without_a_path_left_out() {
    let dir = TestDir::new();
    let f = folders(&dir);
    std::fs::create_dir_all(&f.state).unwrap();
    std::fs::write(
        f.state.join("agents.conf"),
        "installed.0 = /h/a\ninstalled.0.scope = user\ninstalled.0.newer.x = 1\ninstalled.1.harness = claude\n",
    )
    .unwrap();
    let read = SkillRecord::read(&f);
    let a = read.at("/h/a").unwrap();
    assert_eq!((a.folder(), a.version()), (None, None));
    assert_eq!(
        read.clone().into_entries().len(),
        1,
        "only the entries with a path"
    );
    read.write(&f).unwrap();
    assert_eq!(
        stored(&dir),
        "installed.0 = /h/a\ninstalled.0.newer.x = 1\ninstalled.0.scope = user\n",
        "kept as it was"
    );
}

#[test]
fn a_record_that_isnt_there_or_cant_be_read_is_empty() {
    let dir = TestDir::new();
    let f = folders(&dir);
    assert_eq!(SkillRecord::read(&f), SkillRecord::default());
    std::fs::create_dir_all(&f.state).unwrap();
    for text in ["not config", "installed = 3"] {
        std::fs::write(f.state.join("agents.conf"), text).unwrap();
        assert_eq!(SkillRecord::read(&f), SkillRecord::default(), "{text}");
    }
}

/// `agents.json`, an earlier atm's, is moved to config the first time it is read: its entries with a path, their
/// fields that are text
#[test]
fn an_earlier_atms_json_record_is_moved_to_config() {
    let dir = TestDir::new();
    let f = folders(&dir);
    std::fs::create_dir_all(&f.state).unwrap();
    let json = f.state.join("agents.json");
    std::fs::write(
        &json,
        r#"{"installed": [
            {"path": "/h/a", "harness": 3, "scope": "user", "version": "1.0", "newer": {"x": 1}},
            {"harness": "claude"},
            {"path": 5},
            "not an entry"
        ]}"#,
    )
    .unwrap();
    let read = SkillRecord::read(&f);
    assert_eq!(read.clone().into_entries().len(), 1);
    let a = read.at("/h/a").unwrap();
    assert_eq!((a.folder(), a.version()), (None, Some("1.0")));
    assert!(!json.exists());
    assert_eq!(
        stored(&dir),
        "installed.0 = /h/a\ninstalled.0.scope = user\ninstalled.0.version = 1.0\n"
    );
}

#[test]
fn a_json_record_that_isnt_json_is_moved_aside() {
    let dir = TestDir::new();
    let f = folders(&dir);
    std::fs::create_dir_all(&f.state).unwrap();
    std::fs::write(f.state.join("agents.json"), "not json").unwrap();
    assert_eq!(SkillRecord::read(&f), SkillRecord::default());
    assert!(!f.state.join("agents.json").exists());
    assert!(!f.state.join("agents.conf").exists());
}

#[test]
fn a_state_folder_that_cant_be_made_is_an_error() {
    let dir = TestDir::new();
    let mut f = folders(&dir);
    std::fs::write(dir.path().join("file"), "").unwrap();
    f.state = dir.path().join("file/state");
    assert!(SkillRecord::default().write(&f).is_err());
}
