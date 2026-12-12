//! `atm agents` in a folder of the test's own (its project in memory, with no working copy, so the folder is the
//! project's): the skills installed, reported and removed, and Claude Code's hook. Without `--project`, the user's
//! folders are in the home folder the runtime's environment names, the test folder's `home`; atm's record of what it
//! wrote is in the test folder's state folder, as its project's environment names it.

use atm_common::Result;
use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::test_project::{JSON, TEXT, command, folder_in, printed, printed_err};
use super::{AgentsCommand, run};
use crate::commands::{Context, WorkingFolder};

fn agents(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> Result<(u8, String)> {
    let code = run(command::<AgentsCommand>(words), ctx, f)?;
    Ok((code, printed()))
}

#[test]
fn the_skills_are_copied_into_the_project_once_and_removed_exactly() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    let install = ["install", "--project", "--harness", "claude"];
    let (code, out) = agents(&mut f, &install, TEXT).unwrap();
    assert_eq!(code, 0, "{out}");
    let lines: Vec<&str> = out.lines().collect();
    let written = lines.len() - 1;
    assert!(written > 0, "{out}");
    assert_eq!(lines[written], format!("{written} written, 0 unchanged"));
    assert!(
        lines[0].starts_with("installed: ")
            && lines[0].contains(".claude")
            && lines[0].ends_with("atm-close-sprint (copy)"),
        "{out}"
    );
    let (_, again) = agents(&mut f, &install, TEXT).unwrap();
    assert!(
        again.ends_with(&format!("0 written, {written} unchanged\n")),
        "{again}"
    );
    let (code, removed) = agents(
        &mut f,
        &["uninstall", "--project", "--harness", "claude"],
        TEXT,
    )
    .unwrap();
    assert_eq!(code, 0);
    assert_eq!(removed.lines().count(), written, "{removed}");
    assert!(
        removed.lines().all(|l| l.starts_with("removed: ")),
        "{removed}"
    );
    assert_eq!(
        agents(
            &mut f,
            &["uninstall", "--project", "--harness", "claude"],
            TEXT
        )
        .unwrap()
        .1,
        "nothing atm installed to remove\n"
    );
}

#[test]
fn the_status_says_each_folder_and_each_skill_s_state() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    let (code, out) = agents(&mut f, &["status", "--project"], TEXT).unwrap();
    assert_eq!(code, 0);
    assert!(out.contains(", project: "), "{out}");
    assert!(
        out.lines().any(|l| l.trim_end().ends_with("missing")),
        "{out}"
    );
    agents(
        &mut f,
        &["install", "--project", "--harness", "claude"],
        TEXT,
    )
    .unwrap();
    let report: Value =
        serde_json::from_str(&agents(&mut f, &["status", "--project"], JSON).unwrap().1).unwrap();
    assert!(
        report.as_array().is_some_and(|folders| !folders.is_empty()),
        "{report}"
    );
}

/// A folder several harnesses read names those found here; one that also reads another folder atm is in lists its
/// skills twice, and is said to
#[test]
fn the_status_names_the_harnesses_found_and_those_listing_the_skills_twice() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    std::fs::create_dir_all(dir.path().join("home/.cursor")).unwrap();
    for harness in ["claude", "cursor"] {
        agents(
            &mut f,
            &["install", "--project", "--harness", harness],
            TEXT,
        )
        .unwrap();
    }
    let (_, out) = agents(&mut f, &["status", "--project"], TEXT).unwrap();
    assert!(out.contains("  read by Cursor here\n"), "{out}");
    assert!(
        out.contains("  listed twice in Cursor (it reads another folder atm is in too"),
        "{out}"
    );
}

#[test]
fn installed_as_json_names_what_was_written_and_an_unknown_harness_is_refused() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    let (_, out) = agents(
        &mut f,
        &["install", "--project", "--harness", "claude"],
        JSON,
    )
    .unwrap();
    let written: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(written["refused"], json!([]));
    assert!(
        !written["written"].as_array().unwrap().is_empty(),
        "{written}"
    );
    assert!(agents(&mut f, &["install", "--project", "--harness", "nope"], TEXT).is_err());
    assert_eq!(printed_err(), "");
}

/// Without `--project`, the user's: the home folder the runtime's environment names, the test's own here. The hook
/// on some events is said with those it isn't on; the skills are reported for the user's folders
#[test]
fn without_a_project_the_hook_and_the_skills_are_the_users() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    // Joined by part, as atm joins it: on Windows, with the platform's separator between each
    let settings = dir
        .path()
        .join("home")
        .join(".claude")
        .join("settings.json");
    let (_, added) = agents(&mut f, &["hooks", "install"], TEXT).unwrap();
    assert!(
        added.starts_with(&format!("atm's hook added to {}: ", settings.display())),
        "{added}"
    );
    let mut on: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    let hooks = on["hooks"].as_object_mut().unwrap();
    let dropped = hooks.keys().next().unwrap().clone();
    hooks.remove(&dropped);
    std::fs::write(&settings, on.to_string()).unwrap();
    let (_, status) = agents(&mut f, &["hooks", "status"], TEXT).unwrap();
    assert!(
        status.trim_end().ends_with(&format!(" (not on {dropped})")),
        "{status}"
    );
    let (_, skills) = agents(&mut f, &["status"], TEXT).unwrap();
    assert!(skills.contains(", user: "), "{skills}");
    let (_, removed) = agents(&mut f, &["uninstall", "--harness", "claude"], JSON).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&removed).unwrap(),
        json!({"removed": []})
    );
}

/// A skill folder of atm's that holds something else is left alone, said on standard error, the exit code 1
#[test]
fn a_folder_in_the_way_is_left_alone_and_said() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    dir.with_file(".claude/skills/atm-do-task/SKILL.md", "someone else's");
    let install = ["install", "--project", "--harness", "claude"];
    assert_eq!(
        run(command::<AgentsCommand>(&install), TEXT, &mut f).unwrap(),
        1
    );
    let said = printed_err();
    assert!(said.starts_with("atm: left alone: "), "{said}");
}

#[test]
fn claude_code_s_hook_is_added_reported_and_removed_in_the_project_s_settings() {
    let dir = TestDir::new();
    let mut f = folder_in(&dir, json!([]));
    let (_, none) = agents(&mut f, &["hooks", "status", "--project"], TEXT).unwrap();
    assert!(none.starts_with("atm's hook isn't in "), "{none}");
    let (_, added) = agents(&mut f, &["hooks", "install", "--project"], TEXT).unwrap();
    assert!(added.starts_with("atm's hook added to "), "{added}");
    let (_, on) = agents(&mut f, &["hooks", "status", "--project"], TEXT).unwrap();
    assert!(
        on.starts_with("atm's hook is in ") && !on.contains("(not on"),
        "{on}"
    );
    let (_, unchanged) = agents(&mut f, &["hooks", "install", "--project"], TEXT).unwrap();
    assert!(unchanged.ends_with(": nothing to change\n"), "{unchanged}");
    let status: Value = serde_json::from_str(
        &agents(&mut f, &["hooks", "status", "--project"], JSON)
            .unwrap()
            .1,
    )
    .unwrap();
    assert!(!status["events"].as_array().unwrap().is_empty(), "{status}");
    let (_, removed) = agents(&mut f, &["hooks", "uninstall", "--project"], JSON).unwrap();
    let removed: Value = serde_json::from_str(&removed).unwrap();
    assert!(
        !removed["changed"].as_array().unwrap().is_empty(),
        "{removed}"
    );
}
