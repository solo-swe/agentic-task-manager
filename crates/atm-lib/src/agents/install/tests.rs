//! Installing and uninstalling the skills in a test's own home and state folders: linked from atm's copies for the
//! user, copied for a project or when asked, recorded, unchanged when already so, updated when not, a folder atm didn't
//! write refused, and only what was recorded removed.

use std::path::Path;

use atm_common::skills::SKILLS;
use serde_json::{Value, json};

use super::super::tests::folders;
use super::{install_skills, uninstall_skills};
use crate::test_dir::TestDir;

fn actions(report: &[Value]) -> Vec<(String, String)> {
    report
        .iter()
        .map(|w| {
            (
                w["harness"].as_str().unwrap().to_owned(),
                w["action"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn record(state: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(state.join("agents.json")).unwrap()).unwrap()
}

#[test]
fn the_users_skills_are_linked_from_atms_copies_and_recorded() {
    let dir = TestDir::new();
    let f = folders(&dir);
    let report = install_skills(&f, None, None, false, "1.0").unwrap();
    assert_eq!(
        report.written.len(),
        SKILLS.len() * 2,
        "Claude Code's and the agents' folders"
    );
    assert_eq!(report.refused, Vec::<Value>::new());
    for w in &report.written {
        assert_eq!(
            (&w["how"], &w["action"]),
            (&json!("link"), &json!("installed")),
            "{w}"
        );
    }
    let (name, _) = SKILLS[0];
    let linked = f.home.join(".claude/skills").join(name);
    assert!(
        std::fs::symlink_metadata(&linked)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let copy =
        std::fs::read_to_string(f.state.join("skills/claude").join(name).join("SKILL.md")).unwrap();
    assert!(
        copy.contains("allowed-tools:"),
        "Claude Code's copy has its pre-approvals"
    );
    let recorded = record(&f.state);
    assert_eq!(
        recorded["installed"].as_array().unwrap().len(),
        SKILLS.len() * 2
    );
    assert_eq!(recorded["installed"][0]["version"], "1.0");
    // Again: as it should be
    let again = install_skills(&f, None, None, false, "1.0").unwrap();
    assert!(
        actions(&again.written)
            .iter()
            .all(|(_, a)| a == "unchanged")
    );
}

#[test]
fn a_copy_is_written_when_asked_or_for_a_project_and_a_stale_one_updated() {
    let dir = TestDir::new();
    let f = folders(&dir);
    install_skills(&f, Some("claude"), None, false, "1.0").unwrap();
    // Asked for copies: each link replaced by a copy
    let copied = install_skills(&f, Some("claude"), None, true, "1.0").unwrap();
    assert!(
        copied
            .written
            .iter()
            .all(|w| w["how"] == "copy" && w["action"] == "updated")
    );
    let (name, _) = SKILLS[0];
    let path = f.home.join(".claude/skills").join(name);
    assert!(
        !std::fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    // A copy changed since: updated
    std::fs::write(path.join("SKILL.md"), "edited").unwrap();
    let again = install_skills(&f, Some("claude"), None, true, "1.0").unwrap();
    assert_eq!(again.written[0]["action"], "updated");
    // A project's: copies in its folder, none for a harness reading another's
    let project = dir.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    let theirs = install_skills(&f, Some("antigravity"), Some(&project), false, "1.0").unwrap();
    assert!(
        theirs.written.is_empty(),
        "antigravity reads the agents' folder in a project"
    );
    let mine = install_skills(&f, Some("agents"), Some(&project), false, "1.0").unwrap();
    assert!(mine.written.iter().all(|w| w["how"] == "copy"));
    assert!(
        project
            .join(".agents/skills")
            .join(name)
            .join("SKILL.md")
            .is_file()
    );
}

#[test]
fn a_folder_atm_didnt_write_is_left_alone() {
    let dir = TestDir::new();
    let f = folders(&dir);
    let (name, _) = SKILLS[0];
    let theirs = f.home.join(".claude/skills").join(name);
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("SKILL.md"), "someone else's").unwrap();
    let report = install_skills(&f, Some("claude"), None, false, "1.0").unwrap();
    assert_eq!(
        report.refused,
        [
            json!({"path": theirs.to_string_lossy(), "reason": "is there already, and atm didn't put it there"})
        ]
    );
    assert_eq!(
        std::fs::read_to_string(theirs.join("SKILL.md")).unwrap(),
        "someone else's"
    );
    assert_eq!(report.written.len(), SKILLS.len() - 1);
}

#[test]
fn uninstalling_removes_only_what_was_recorded_for_the_scope_asked() {
    let dir = TestDir::new();
    let f = folders(&dir);
    let project = dir.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    install_skills(&f, None, None, false, "1.0").unwrap();
    install_skills(&f, Some("claude"), Some(&project), false, "1.0").unwrap();
    // A skill folder of someone else's beside atm's stays
    let foreign = f.home.join(".claude/skills/theirs");
    std::fs::create_dir_all(&foreign).unwrap();
    // The project's only
    let removed = uninstall_skills(&f, Some("claude"), Some(&project)).unwrap();
    assert_eq!(removed.len(), SKILLS.len());
    assert!(
        removed
            .iter()
            .all(|p| p.starts_with(&project.to_string_lossy().to_string()))
    );
    assert!(
        f.home.join(".claude/skills").join(SKILLS[0].0).exists(),
        "the user's stay"
    );
    // The user's: links and atm's copies
    let removed = uninstall_skills(&f, None, None).unwrap();
    assert_eq!(removed.len(), SKILLS.len() * 2);
    assert!(!f.state.join("skills/claude").exists() && !f.state.join("skills/agents").exists());
    assert!(foreign.is_dir());
    assert_eq!(record(&f.state)["installed"], json!([]));
    assert_eq!(
        uninstall_skills(&f, None, None).unwrap(),
        Vec::<String>::new(),
        "nothing left"
    );
    assert!(uninstall_skills(&f, Some("nope"), None).is_err());
}

#[test]
fn a_record_that_cant_be_read_is_none_and_an_install_starts_it_again() {
    let dir = TestDir::new();
    let f = folders(&dir);
    std::fs::create_dir_all(&f.state).unwrap();
    std::fs::write(f.state.join("agents.json"), "not json").unwrap();
    let report = install_skills(&f, Some("agents"), None, false, "1.0").unwrap();
    assert!(report.written.iter().all(|w| w["action"] == "installed"));
    assert_eq!(
        record(&f.state)["installed"].as_array().unwrap().len(),
        SKILLS.len()
    );
}
