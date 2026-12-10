//! What is installed where, in a test's own home and state folders: each skill missing, linked, copied, stale or not
//! atm's, the tools found, and the tools that would list atm's skills twice.

use std::collections::BTreeSet;

use atm_common::skills::SKILLS;
use serde_json::json;

use super::super::install::install_skills;
use super::super::tests::folders;
use super::{FolderSkills, SkillState, skills_status};
use atm_common::test_dir::TestDir;

fn of<'a>(report: &'a [FolderSkills], folder: &str, scope: &str) -> &'a FolderSkills {
    report
        .iter()
        .find(|r| r.folder.id == folder && r.scope.name() == scope)
        .unwrap()
}

fn states(report: &FolderSkills) -> BTreeSet<&'static str> {
    report.skills.iter().map(|s| s.state.name()).collect()
}

fn duplicates(report: &FolderSkills) -> Vec<&'static str> {
    report.duplicates.iter().map(|h| h.label).collect()
}

#[test]
fn nothing_installed_is_missing_everywhere_and_no_tool_found() {
    let dir = TestDir::new();
    let report = skills_status(&folders(&dir), None, "1.0");
    assert_eq!(report.len(), 3, "a user's folder per harness");
    for r in &report {
        assert_eq!(states(r), BTreeSet::from(["missing"]), "{}", r.folder.id);
        assert_eq!(
            (r.detected, r.version.as_str(), r.duplicates.len()),
            (false, "1.0", 0)
        );
        assert!(r.skills.iter().all(|s| s.version.is_none()));
    }
}

#[test]
fn a_report_is_served_with_its_fields_in_order_and_each_state_by_its_name() {
    let dir = TestDir::new();
    let report = skills_status(&folders(&dir), None, "1.0");
    let served = json!(report[0]);
    let keys: Vec<&String> = served.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "harness",
            "label",
            "detected",
            "scope",
            "folder",
            "version",
            "skills",
            "tools",
            "duplicates"
        ]
    );
    assert_eq!(
        (&served["harness"], &served["label"], &served["scope"]),
        (&json!("claude"), &json!("Claude Code"), &json!("user"))
    );
    assert_eq!(served["folder"], json!(report[0].path));
    assert_eq!(
        served["tools"],
        json!([{"tool": "claude", "label": "Claude Code", "detected": false}])
    );
    assert_eq!(served["skills"][0]["skill"], json!(SKILLS[0].name));
    assert_eq!(served["skills"][0]["state"], "missing");
    assert_eq!(served["skills"][0]["version"], json!(null));
    for state in [
        SkillState::Missing,
        SkillState::NotAtms,
        SkillState::Stale,
        SkillState::Linked,
        SkillState::Copied,
    ] {
        assert_eq!(json!(state), json!(state.name()));
    }
}

#[test]
fn each_skill_says_whether_it_is_linked_copied_stale_or_not_atms() {
    let dir = TestDir::new();
    let f = folders(&dir);
    install_skills(&f, Some("claude"), None, false, "0.9").unwrap();
    install_skills(&f, Some("agents"), None, true, "0.9").unwrap();
    let report = skills_status(&f, None, "1.0");
    assert_eq!(
        states(of(&report, "claude", "user")),
        BTreeSet::from(["linked"])
    );
    assert_eq!(
        states(of(&report, "agents", "user")),
        BTreeSet::from(["copied"])
    );
    assert_eq!(
        of(&report, "claude", "user").skills[0].version.as_deref(),
        Some("0.9"),
        "the version it was installed by"
    );
    // A copy edited since, and a folder atm didn't write
    let name = SKILLS[0].name;
    std::fs::write(
        f.home.join(".agents/skills").join(name).join("SKILL.md"),
        "edited",
    )
    .unwrap();
    std::fs::create_dir_all(f.home.join(".gemini/config/skills").join(name)).unwrap();
    let report = skills_status(&f, None, "1.0");
    assert_eq!(
        of(&report, "agents", "user").skills[0].state,
        SkillState::Stale
    );
    assert_eq!(
        of(&report, "antigravity", "user").skills[0].state,
        SkillState::NotAtms
    );
}

#[test]
fn a_project_adds_its_folders_and_the_tools_found_are_said() {
    let dir = TestDir::new();
    let f = folders(&dir);
    let project = dir.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(f.home.join(".codex")).unwrap();
    let report = skills_status(&f, Some(&project), "1.0");
    // The user's three, and the project's two (antigravity reads the agents' folder there)
    assert_eq!(report.len(), 5);
    let agents = of(&report, "agents", "project");
    assert!(agents.path.ends_with(".agents/skills"));
    assert!(agents.detected, "Codex is found");
    let found: Vec<&str> = agents
        .harnesses
        .iter()
        .filter(|p| p.detected)
        .map(|p| p.harness.id)
        .collect();
    assert_eq!(found, ["codex"]);
}

#[test]
fn a_tool_reading_two_folders_with_atms_skills_lists_them_twice() {
    let dir = TestDir::new();
    let f = folders(&dir);
    // Cursor reads the agents' folder and Claude Code's
    std::fs::create_dir_all(f.home.join(".cursor")).unwrap();
    install_skills(&f, Some("agents"), None, false, "1.0").unwrap();
    assert_eq!(
        duplicates(of(&skills_status(&f, None, "1.0"), "agents", "user")),
        Vec::<&str>::new(),
        "one folder"
    );
    install_skills(&f, Some("claude"), None, false, "1.0").unwrap();
    let report = skills_status(&f, None, "1.0");
    assert_eq!(duplicates(of(&report, "agents", "user")), ["Cursor"]);
    assert_eq!(
        json!(of(&report, "agents", "user"))["duplicates"],
        json!(["Cursor"])
    );
    assert_eq!(
        duplicates(of(&report, "claude", "user")),
        Vec::<&str>::new()
    );
}

#[test]
fn a_harness_not_found_lists_nothing_twice() {
    let dir = TestDir::new();
    let f = folders(&dir);
    install_skills(&f, Some("agents"), None, false, "1.0").unwrap();
    install_skills(&f, Some("claude"), None, false, "1.0").unwrap();
    let report = skills_status(&f, None, "1.0");
    assert_eq!(
        duplicates(of(&report, "agents", "user")),
        Vec::<&str>::new()
    );
}

#[test]
fn a_projects_skills_and_the_users_are_counted_apart_for_duplicates() {
    let dir = TestDir::new();
    let f = folders(&dir);
    let project = dir.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(f.home.join(".cursor")).unwrap();
    // The agents' folder in the project, Claude Code's for the user only
    install_skills(&f, Some("agents"), Some(&project), false, "1.0").unwrap();
    install_skills(&f, Some("claude"), None, false, "1.0").unwrap();
    let report = skills_status(&f, Some(&project), "1.0");
    assert_eq!(
        duplicates(of(&report, "agents", "project")),
        Vec::<&str>::new()
    );
}
