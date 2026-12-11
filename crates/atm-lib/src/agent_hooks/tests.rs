//! atm's hook in a project's Claude Code settings, in a test's own folder: added to each event once, removed by its
//! own entries only, what is on said, and a settings file atm can't read or that isn't as it expects left alone.

use std::path::Path;

use serde_json::{Value, json};

use super::{
    HOOK_COMMAND, HOOK_EVENTS, HookInput, has_ours, hooks_status, install_hooks, settings_file,
    uninstall_hooks,
};
use atm_common::test_dir::TestDir;

#[test]
fn a_hooks_input_is_its_event_session_and_folder_each_none_when_not_text() {
    assert_eq!(
        HookInput::parse(
            r#"{"hook_event_name": "Stop", "session_id": "s1", "cwd": "/p", "other": [1]}"#
        ),
        HookInput {
            hook_event_name: Some("Stop".into()),
            session_id: Some("s1".into()),
            cwd: Some("/p".into()),
        }
    );
    assert_eq!(
        HookInput::parse(r#"{"hook_event_name": 3, "session_id": null}"#),
        HookInput::default()
    );
    // Not Claude Code's: none of them
    for text in ["", "nope", "[\"Stop\", \"s1\", \"/p\"]", "3"] {
        assert_eq!(HookInput::parse(text), HookInput::default(), "{text}");
    }
}

/// No events
const NONE: [String; 0] = [];

fn settings_of(dir: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join(".claude/settings.json")).unwrap())
        .unwrap()
}

fn with_settings(text: &str) -> TestDir {
    let project = TestDir::new();
    std::fs::create_dir_all(project.path().join(".claude")).unwrap();
    std::fs::write(project.path().join(".claude/settings.json"), text).unwrap();
    project
}

#[test]
fn the_settings_are_the_projects_or_else_the_users() {
    let project = TestDir::new();
    assert_eq!(
        settings_file(Some(project.path())).unwrap(),
        project.path().join(".claude/settings.json")
    );
    if let Some(home) = atm_common::home::home_dir() {
        assert_eq!(
            settings_file(None).unwrap(),
            home.join(".claude/settings.json")
        );
    }
}

#[test]
fn install_adds_atms_hook_to_each_event_once_and_keeps_every_other_setting_in_its_order() {
    let theirs = json!({
        "permissions": {"allow": ["Bash(ls)"]},
        "hooks": {
            "PostToolUse": [{"matcher": "Write", "hooks": [{"type": "command", "command": "prettier"}]}],
            "PreCompact": [{"hooks": [{"type": "command", "command": "echo"}]}]
        },
        "model": "opus"
    });
    let project = with_settings(&theirs.to_string());
    let first = install_hooks(Some(project.path())).unwrap();
    assert_eq!(first.changed, HOOK_EVENTS.map(String::from));
    assert_eq!(
        first.file,
        project
            .path()
            .join(".claude/settings.json")
            .display()
            .to_string()
    );
    let after = settings_of(project.path());
    let keys: Vec<&String> = after.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["permissions", "hooks", "model"]);
    assert_eq!(after["permissions"], theirs["permissions"]);
    assert_eq!(after["hooks"]["PreCompact"], theirs["hooks"]["PreCompact"]);
    // Theirs first, atm's after
    assert_eq!(
        after["hooks"]["PostToolUse"][0],
        theirs["hooks"]["PostToolUse"][0]
    );
    assert_eq!(
        after["hooks"]["PostToolUse"][1]["hooks"][0]["command"],
        HOOK_COMMAND
    );
    assert_eq!(after["hooks"]["PostToolUse"][1]["hooks"][0]["timeout"], 10);
    for event in HOOK_EVENTS {
        assert!(has_ours(&after["hooks"][event]), "{event}");
    }
    // Again: nothing changes
    assert_eq!(install_hooks(Some(project.path())).unwrap().changed, NONE);
    assert_eq!(settings_of(project.path()), after);
    assert_eq!(
        hooks_status(Some(project.path())).unwrap().1,
        HOOK_EVENTS.map(String::from)
    );
}

#[test]
fn install_adds_only_the_events_it_isnt_on_yet() {
    let ours = json!({"hooks": [{"type": "command", "command": HOOK_COMMAND}]});
    let project = with_settings(&json!({"hooks": {"Stop": [ours]}}).to_string());
    assert_eq!(
        install_hooks(Some(project.path())).unwrap().changed,
        ["UserPromptSubmit", "PostToolUse"]
    );
    assert_eq!(
        settings_of(project.path())["hooks"]["Stop"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn uninstall_removes_atms_entries_only_and_leaves_the_file_as_it_was_before() {
    let theirs = json!({
        "hooks": {"PostToolUse": [{"matcher": "Write", "hooks": [{"type": "command", "command": "prettier"}]}]},
        "model": "opus"
    });
    let project = with_settings(&theirs.to_string());
    install_hooks(Some(project.path())).unwrap();
    let removed = uninstall_hooks(Some(project.path())).unwrap();
    assert_eq!(removed.changed.len(), 3);
    assert_eq!(settings_of(project.path()), theirs);
    assert_eq!(uninstall_hooks(Some(project.path())).unwrap().changed, NONE);
    assert_eq!(hooks_status(Some(project.path())).unwrap().1, NONE);
}

#[test]
fn uninstall_keeps_a_group_with_other_commands_and_events_it_cant_read() {
    let mixed = json!({"hooks": [
        {"type": "command", "command": "prettier"},
        {"type": "command", "command": HOOK_COMMAND},
    ]});
    let project =
        with_settings(&json!({"hooks": {"Stop": [mixed], "Odd": "not a list"}}).to_string());
    assert_eq!(
        uninstall_hooks(Some(project.path())).unwrap().changed,
        ["Stop"]
    );
    assert_eq!(
        settings_of(project.path()),
        json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "prettier"}]}], "Odd": "not a list"}})
    );
}

#[test]
fn a_new_file_gets_the_hooks_alone_and_uninstalling_them_leaves_an_empty_object() {
    let project = TestDir::new();
    assert_eq!(
        uninstall_hooks(Some(project.path())).unwrap().changed,
        NONE,
        "no file: nothing"
    );
    assert!(
        !project.path().join(".claude").exists(),
        "and nothing written"
    );
    install_hooks(Some(project.path())).unwrap();
    let after = settings_of(project.path());
    assert_eq!(
        after.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["hooks"]
    );
    uninstall_hooks(Some(project.path())).unwrap();
    assert_eq!(settings_of(project.path()), json!({}));
}

#[test]
fn an_empty_settings_file_is_no_settings() {
    let project = with_settings("  \n");
    assert_eq!(
        install_hooks(Some(project.path())).unwrap().changed.len(),
        3
    );
}

#[test]
fn a_settings_file_that_isnt_a_json_object_or_hooks_that_arent_is_left_alone() {
    for text in [
        "[1, 2]",
        "{not json",
        r#"{"hooks": []}"#,
        r#"{"hooks": {"Stop": {}}}"#,
    ] {
        let project = with_settings(text);
        let file = project.path().join(".claude/settings.json");
        let error = install_hooks(Some(project.path())).unwrap_err();
        assert_eq!(error.code(), 2, "{text}");
        assert!(
            error.to_string().contains("leaves it alone"),
            "{text}: {error}"
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        assert_eq!(
            hooks_status(Some(project.path())).unwrap().1,
            NONE,
            "{text}: none on"
        );
    }
    assert!(uninstall_hooks(Some(with_settings("[1]").path())).is_err());
}

#[test]
fn a_settings_file_that_cant_be_read_is_refused_and_counts_as_none() {
    // A folder where the file should be
    let project = TestDir::new();
    std::fs::create_dir_all(project.path().join(".claude/settings.json")).unwrap();
    let error = install_hooks(Some(project.path())).unwrap_err();
    assert_eq!(error.code(), 1, "{error}");
    assert_eq!(hooks_status(Some(project.path())).unwrap().1, NONE);
}
