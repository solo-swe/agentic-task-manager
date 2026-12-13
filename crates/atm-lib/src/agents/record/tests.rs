//! The record of what install wrote, in a test's own state folder: written by path and read back, an entry replaced at
//! its path, a field it doesn't know kept, and a record that can't be read, or an entry without a path, left out.

use serde_json::{Value, json};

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

fn stored(dir: &TestDir) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir.path().join("state/agents.json")).unwrap())
        .unwrap()
}

#[test]
fn an_entry_is_written_by_path_with_its_fields_in_order_and_read_back() {
    let dir = TestDir::new();
    let f = folders(&dir);
    let mut record = SkillRecord::default();
    record.put(entry("/h/b", "1.0"));
    record.put(entry("/h/a", "1.0"));
    record.clone().write(&f).unwrap();
    let file = stored(&dir);
    assert_eq!(
        file["installed"][0],
        json!({"path": "/h/a", "harness": "claude", "skill": SKILLS[0].name, "how": "link", "scope": "user", "version": "1.0"})
    );
    assert_eq!(file["installed"][1]["path"], "/h/b", "by path");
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
fn a_field_this_atm_doesnt_know_is_kept_and_one_that_isnt_text_reads_as_none() {
    let dir = TestDir::new();
    let f = folders(&dir);
    std::fs::create_dir_all(&f.state).unwrap();
    std::fs::write(
        f.state.join("agents.json"),
        json!({"installed": [
            {"path": "/h/a", "harness": 3, "scope": "user", "version": 1, "newer": {"x": 1}},
            {"harness": "claude"},
            {"path": 5},
            "not an entry"
        ]})
        .to_string(),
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
        stored(&dir)["installed"],
        json!([{"path": "/h/a", "harness": 3, "scope": "user", "version": 1, "newer": {"x": 1}}]),
        "kept as it was"
    );
}

#[test]
fn a_record_that_isnt_there_or_cant_be_read_is_empty() {
    let dir = TestDir::new();
    let f = folders(&dir);
    assert_eq!(SkillRecord::read(&f), SkillRecord::default());
    std::fs::create_dir_all(&f.state).unwrap();
    for text in ["not json", "[]", r#"{"installed": 3}"#] {
        std::fs::write(f.state.join("agents.json"), text).unwrap();
        assert_eq!(SkillRecord::read(&f), SkillRecord::default(), "{text}");
    }
}

#[test]
fn a_state_folder_that_cant_be_made_is_an_error() {
    let dir = TestDir::new();
    let mut f = folders(&dir);
    std::fs::write(dir.path().join("file"), "").unwrap();
    f.state = dir.path().join("file/state");
    assert!(SkillRecord::default().write(&f).is_err());
}
