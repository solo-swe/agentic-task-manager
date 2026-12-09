//! What is installed where, in a test's own home and state folders: each skill missing, linked, copied, stale or not
//! atm's, the tools found, and the tools that would list atm's skills twice.

use std::collections::BTreeSet;

use atm_common::skills::SKILLS;
use serde_json::{Value, json};

use super::super::install_skills;
use super::super::tests::folders;
use super::skills_status;
use crate::test_dir::TestDir;

fn of<'a>(report: &'a [Value], harness: &str, scope: &str) -> &'a Value {
    report
        .iter()
        .find(|r| r["harness"] == harness && r["scope"] == scope)
        .unwrap()
}

fn states(report: &Value) -> BTreeSet<String> {
    report["skills"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["state"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn nothing_installed_is_missing_everywhere_and_no_tool_found() {
    let dir = TestDir::new();
    let report = skills_status(&folders(&dir), None, "1.0");
    assert_eq!(report.len(), 3, "a user's folder per harness");
    for r in &report {
        assert_eq!(
            states(r),
            BTreeSet::from(["missing".to_string()]),
            "{}",
            r["harness"]
        );
        assert_eq!(
            (&r["detected"], &r["version"], &r["duplicates"]),
            (&json!(false), &json!("1.0"), &json!([]))
        );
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
        BTreeSet::from(["linked".to_string()])
    );
    assert_eq!(
        states(of(&report, "agents", "user")),
        BTreeSet::from(["copied".to_string()])
    );
    assert_eq!(
        of(&report, "claude", "user")["skills"][0]["version"],
        "0.9",
        "the version it was installed by"
    );
    // A copy edited since, and a folder atm didn't write
    let (name, _) = SKILLS[0];
    std::fs::write(
        f.home.join(".agents/skills").join(name).join("SKILL.md"),
        "edited",
    )
    .unwrap();
    std::fs::create_dir_all(f.home.join(".gemini/config/skills").join(name)).unwrap();
    let report = skills_status(&f, None, "1.0");
    assert_eq!(of(&report, "agents", "user")["skills"][0]["state"], "stale");
    assert_eq!(
        of(&report, "antigravity", "user")["skills"][0]["state"],
        "not atm's"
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
    assert!(
        agents["folder"]
            .as_str()
            .unwrap()
            .ends_with(".agents/skills")
    );
    assert_eq!(agents["detected"], true, "Codex is found");
    let codex = agents["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tool"] == "codex")
        .unwrap()
        .clone();
    assert_eq!(codex["detected"], true);
}

#[test]
fn a_tool_reading_two_folders_with_atms_skills_lists_them_twice() {
    let dir = TestDir::new();
    let f = folders(&dir);
    // Cursor reads the agents' folder and Claude Code's
    std::fs::create_dir_all(f.home.join(".cursor")).unwrap();
    install_skills(&f, Some("agents"), None, false, "1.0").unwrap();
    assert_eq!(
        of(&skills_status(&f, None, "1.0"), "agents", "user")["duplicates"],
        json!([]),
        "one folder"
    );
    install_skills(&f, Some("claude"), None, false, "1.0").unwrap();
    let report = skills_status(&f, None, "1.0");
    assert_eq!(
        of(&report, "agents", "user")["duplicates"],
        json!(["Cursor"])
    );
    assert_eq!(of(&report, "claude", "user")["duplicates"], json!([]));
}
