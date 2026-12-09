//! The harness table: the IDs `--harness` takes, a tool naming the folder it reads, which harnesses an install takes by
//! default or by the tools found, and each harness's text of a skill.

use std::path::Path;

use atm_common::Error;
use atm_common::skills::{SKILLS, claude_code_allowed_tools};

use super::{HARNESSES, UserFolders, harness_ids, skill_text, to_install, to_uninstall};
use crate::test_dir::TestDir;

pub(super) fn folders(dir: &TestDir) -> UserFolders {
    UserFolders {
        home: dir.path().join("home"),
        state: dir.path().join("state"),
    }
}

fn ids(list: &[&super::Harness]) -> Vec<&'static str> {
    list.iter().map(|h| h.id).collect()
}

#[test]
fn claude_code_gets_its_pre_approvals_in_the_frontmatter() {
    let (name, core) = SKILLS[0];
    let text = skill_text(&HARNESSES[0], name, core);
    let tools = claude_code_allowed_tools(name).unwrap();
    assert!(text.contains(&format!("\nallowed-tools: {tools}\n---\n")));
    assert!(text.starts_with(&format!("---\nname: {name}\n")));
}

#[test]
fn a_skill_without_a_closing_frontmatter_is_left_as_it_is() {
    assert_eq!(
        skill_text(&HARNESSES[0], SKILLS[0].0, "no frontmatter"),
        "no frontmatter"
    );
}

#[test]
fn only_claude_code_gets_the_pre_approvals() {
    let (name, core) = SKILLS[0];
    for h in &HARNESSES[1..] {
        assert_eq!(skill_text(h, name, core), core, "{}", h.id);
    }
}

#[test]
fn an_unknown_harness_names_the_known_ones() {
    assert_eq!(
        to_install(Some("nope"), Path::new("/")).unwrap_err(),
        Error::Invalid(
            "no harness 'nope' (atm knows: claude, agents, antigravity, codex, copilot, cursor, opencode, gemini)".into()
        )
    );
    assert_eq!(to_uninstall(None).unwrap().len(), HARNESSES.len());
    assert!(to_uninstall(Some("nope")).is_err());
}

#[test]
fn a_tool_names_the_folder_it_reads() {
    for (tool, harness) in [
        ("codex", "agents"),
        ("cursor", "agents"),
        ("agents", "agents"),
        ("antigravity", "antigravity"),
        ("claude", "claude"),
    ] {
        assert_eq!(
            to_install(Some(tool), Path::new("/")).unwrap()[0].id,
            harness,
            "{tool}"
        );
        assert_eq!(to_uninstall(Some(tool)).unwrap()[0].id, harness, "{tool}");
    }
}

#[test]
fn an_install_takes_the_default_harnesses_and_those_whose_tools_are_found() {
    let dir = TestDir::new();
    let home = folders(&dir).home;
    assert_eq!(ids(&to_install(None, &home).unwrap()), ["claude", "agents"]);
    std::fs::create_dir_all(home.join(".gemini/antigravity-cli")).unwrap();
    assert_eq!(
        ids(&to_install(None, &home).unwrap()),
        ["claude", "agents", "antigravity"]
    );
}

#[test]
fn every_tool_id_is_unique_and_no_folder_is_written_twice_for_a_project() {
    let ids: Vec<&str> = harness_ids().into_iter().map(|(id, _)| id).collect();
    let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
    let project: Vec<&str> = HARNESSES.iter().filter_map(|h| h.project_dir).collect();
    let unique: std::collections::BTreeSet<&str> = project.iter().copied().collect();
    assert_eq!(unique.len(), project.len());
}

#[test]
fn the_users_folders_are_their_home_and_atms_state_folder() {
    let folders = UserFolders::of_user();
    assert_eq!(folders.state, atm_common::home::state_dir());
    assert!(folders.home.is_absolute() || folders.home == Path::new("~"));
}
