//! The skill folders and their harnesses: the IDs `--harness` takes, a harness naming the folder it reads, which
//! folders an install takes by default or by the harnesses found, where each folder is, how a skill goes in it, and
//! its text of a skill.

use std::collections::BTreeSet;
use std::path::Path;

use atm_common::Error;
use serde_json::json;

use super::{
    SKILL_FOLDERS, SKILLS, SkillCopy, SkillFolder, SkillScope, UserFolders, harness_ids,
    to_install, to_uninstall,
};
use atm_common::test_dir::TestDir;
use atm_common::test_path::{absolute as made_up, absolute_text as made_up_text};

pub(super) fn folders(dir: &TestDir) -> UserFolders {
    UserFolders {
        home: dir.path().join("home"),
        state: dir.path().join("state"),
    }
}

fn ids(list: &[&SkillFolder]) -> Vec<&'static str> {
    list.iter().map(|f| f.id).collect()
}

fn folder(id: &str) -> &'static SkillFolder {
    SkillFolder::named(id).unwrap()
}

#[test]
fn only_claude_codes_folder_gets_the_pre_approvals() {
    let skill = &SKILLS[0];
    assert_eq!(
        folder("claude").text_of(skill),
        skill.text_with_allowed_tools()
    );
    assert_ne!(folder("claude").text_of(skill), skill.text);
    for f in &SKILL_FOLDERS[1..] {
        assert_eq!(f.text_of(skill), skill.text, "{}", f.id);
    }
}

#[test]
fn an_unknown_harness_names_the_known_ones() {
    assert_eq!(
        SkillFolder::named("nope").unwrap_err(),
        Error::Invalid(
            "no harness 'nope' (atm knows: claude, agents, antigravity, codex, copilot, cursor, opencode, gemini)".into()
        )
    );
    assert!(to_install(Some("nope"), Path::new("/")).is_err());
    assert_eq!(to_uninstall(None).unwrap().len(), SKILL_FOLDERS.len());
    assert!(to_uninstall(Some("nope")).is_err());
}

#[test]
fn a_harness_names_the_folder_it_reads() {
    for (harness, skill_folder) in [
        ("codex", "agents"),
        ("cursor", "agents"),
        ("agents", "agents"),
        ("antigravity", "antigravity"),
        ("claude", "claude"),
    ] {
        assert_eq!(folder(harness).id, skill_folder, "{harness}");
        assert_eq!(
            to_install(Some(harness), Path::new("/")).unwrap()[0].id,
            skill_folder
        );
        assert_eq!(to_uninstall(Some(harness)).unwrap()[0].id, skill_folder);
    }
}

#[test]
fn an_install_takes_the_default_folders_and_those_whose_harnesses_are_found() {
    let dir = TestDir::new();
    let home = folders(&dir).home;
    assert_eq!(ids(&to_install(None, &home).unwrap()), ["claude", "agents"]);
    assert!(!folder("antigravity").is_read_here(&home));
    std::fs::create_dir_all(home.join(".gemini/antigravity-cli")).unwrap();
    assert!(folder("antigravity").is_read_here(&home));
    assert!(folder("antigravity").harnesses[0].is_installed(&home));
    assert_eq!(
        ids(&to_install(None, &home).unwrap()),
        ["claude", "agents", "antigravity"]
    );
}

#[test]
fn a_folder_is_the_users_in_the_home_folder_or_a_projects_unless_another_is_the_same_there() {
    // Made-up folders, absolute on every platform (ATM-994)
    let (home, project) = (made_up("home/u"), made_up("work/p"));
    let (home, project) = (home.as_path(), project.as_path());
    assert_eq!(
        folder("claude").place(None, home),
        Some((home.join(".claude/skills"), SkillScope::User))
    );
    assert_eq!(
        folder("agents").place(Some(project), home),
        Some((project.join(".agents/skills"), SkillScope::Project))
    );
    assert_eq!(folder("antigravity").place(Some(project), home), None);
    assert_eq!(
        folder("antigravity").place(None, home),
        Some((home.join(".gemini/config/skills"), SkillScope::User))
    );
}

#[test]
fn a_skill_is_linked_for_the_user_and_copied_for_a_project_or_when_asked() {
    let claude = folder("claude");
    for (scope, copy, how) in [
        (SkillScope::User, false, SkillCopy::Link),
        (SkillScope::User, true, SkillCopy::Copy),
        (SkillScope::Project, false, SkillCopy::Copy),
        (SkillScope::Project, true, SkillCopy::Copy),
    ] {
        assert_eq!(claude.copy_for(scope, copy), how, "{scope:?} {copy}");
    }
    let no_links = SkillFolder {
        links: false,
        ..*claude
    };
    assert_eq!(no_links.copy_for(SkillScope::User, false), SkillCopy::Copy);
}

#[test]
fn folders_harnesses_and_scopes_are_served_by_their_ids() {
    let agents = folder("agents");
    assert_eq!(json!(agents), json!("agents"));
    assert_eq!(json!(agents.harnesses[0]), json!("codex"));
    for (scope, name) in [(SkillScope::User, "user"), (SkillScope::Project, "project")] {
        assert_eq!((scope.name(), json!(scope)), (name, json!(name)));
    }
}

#[test]
fn every_harness_id_is_unique_and_no_folder_is_written_twice_for_a_project() {
    let ids: Vec<&str> = harness_ids().into_iter().map(|(id, _)| id).collect();
    let unique: BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
    let project: Vec<&str> = SKILL_FOLDERS.iter().filter_map(|f| f.project_dir).collect();
    let unique: BTreeSet<&str> = project.iter().copied().collect();
    assert_eq!(unique.len(), project.len());
    // A harness reading another folder names one atm knows
    for f in SKILL_FOLDERS {
        for h in f.harnesses {
            for other in h.also {
                assert!(SkillFolder::named(other).is_ok(), "{} reads {other}", h.id);
            }
        }
    }
}

/// A runtime's harnesses are in the home its environment names, else the user's, and keep atm's copies and record in
/// its state folder
#[test]
fn a_runtimes_harnesses_are_in_the_home_its_environment_names_else_the_users_and_its_state_folder()
{
    let in_env = |vars: &[(&str, &str)]| {
        crate::runtime::MemoryRuntime::default()
            .in_environment(atm_common::environment::FakeEnvironment::of(vars))
            .with_state_dir(&made_up("s"))
            .runtime()
            .harnesses()
            .folders
    };
    let folders = in_env(&[("HOME", made_up_text("h").as_str())]);
    assert_eq!(folders.home, made_up("h"));
    assert_eq!(folders.state, made_up("s").join("state"));
    // No home folder in it: `~`, never the user's
    assert_eq!(in_env(&[]).home, Path::new("~"));
}

/// Claude Code's settings file, atm's hook's, is the project's, else the one in the runtime's home
#[test]
fn the_hooks_file_is_the_projects_else_the_one_in_the_runtimes_home() {
    let harnesses = crate::runtime::MemoryRuntime::default()
        .in_environment(atm_common::environment::FakeEnvironment::of(&[(
            "HOME",
            made_up_text("h").as_str(),
        )]))
        .runtime()
        .harnesses();
    assert_eq!(
        harnesses.hooks_file(Some(&made_up("p"))),
        made_up("p").join(".claude").join("settings.json")
    );
    assert_eq!(
        harnesses.hooks_file(None),
        made_up("h").join(".claude").join("settings.json")
    );
}

/// What a runtime's harnesses install, they report and uninstall: in the test's own home and state folders
#[test]
fn a_runtimes_harnesses_install_report_and_uninstall_in_its_folders() {
    let dir = TestDir::new();
    let home = dir.path().join("home");
    let harnesses = crate::runtime::MemoryRuntime::default()
        .in_environment(atm_common::environment::FakeEnvironment::of(&[(
            "HOME",
            home.to_str().unwrap(),
        )]))
        .with_state_dir(dir.path())
        .runtime()
        .harnesses();
    assert_eq!(harnesses.folders, folders(&dir));
    let report = harnesses
        .install(Some("claude"), None, false, "1.0")
        .unwrap();
    assert_eq!(report.written.len(), SKILLS.len());
    assert!(home.join(".claude/skills").join(SKILLS[0].name).exists());
    let status = harnesses.status(None, "1.0");
    let claude = status
        .iter()
        .find(|f| f.folder.id == "claude" && f.scope == SkillScope::User)
        .unwrap();
    assert!(
        claude
            .skills
            .iter()
            .all(|s| s.state == super::SkillState::Linked)
    );
    // One removed by hand meanwhile: the rest are removed, it is no longer listed
    let gone = home.join(".claude/skills").join(SKILLS[0].name);
    std::fs::remove_file(&gone)
        .or_else(|_| std::fs::remove_dir(&gone))
        .unwrap();
    let removed = harnesses.uninstall(Some("claude"), None).unwrap();
    assert_eq!(removed.len(), SKILLS.len() - 1);
    assert!(!home.join(".claude/skills").join(SKILLS[1].name).exists());
    // A folder that can't be written in: refused, saying where
    let _ = std::fs::remove_dir_all(home.join(".claude/skills"));
    std::fs::write(home.join(".claude/skills"), "a file").unwrap();
    let refused = harnesses
        .install(Some("claude"), None, false, "1.0")
        .unwrap_err();
    assert!(refused.to_string().contains(".claude"), "{refused}");
}
