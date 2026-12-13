//! Files and folders in a test's own folder: a file replaced whole, the state folder and its private files its
//! owner's only, and the legacy folder moved once.

use std::fs;

use super::super::{MOVED_NOTE, move_legacy_state, write_text_atomic};
use crate::FakeEnvironment;
use crate::scratch::Scratch;

#[test]
fn the_config_files_state_folder_comes_after_the_variables_and_a_broken_file_is_passed_over() {
    let dir = Scratch::new();
    let file = dir.with_file("atm/config", "state.dir = kept\n");
    let config = ("ATM_CONFIG", file.to_str().unwrap());
    let state = |vars: &[(&str, &str)]| super::super::state_dir_in(&FakeEnvironment::of(vars));
    assert_eq!(state(&[config]), dir.join("atm/kept"));
    let set = crate::test_path::absolute_text("h");
    assert_eq!(
        state(&[config, ("ATM_HOME", set.as_str())]),
        crate::test_path::absolute("h")
    );
    let broken = dir.with_file("broken", "nonsense\n");
    assert_ne!(
        state(&[("ATM_CONFIG", broken.to_str().unwrap())]),
        dir.join("kept"),
        "the platform's"
    );
}

#[test]
fn a_file_is_replaced_whole() {
    let dir = Scratch::new();
    let file = dir.join("x.json");
    write_text_atomic(&file, "one\n").unwrap();
    write_text_atomic(&file, "two\n").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "two\n");
    assert_eq!(
        fs::read_dir(&dir.0).unwrap().count(),
        1,
        "no partial file is left"
    );
}

#[test]
fn a_file_that_cant_be_written_leaves_nothing_behind() {
    let dir = Scratch::new();
    assert!(write_text_atomic(&dir.join("missing/x.json"), "one").is_err());
    // A folder where the file goes: written, but not moved into place
    fs::create_dir(dir.join("taken")).unwrap();
    fs::write(dir.join("taken/inside"), "").unwrap();
    assert!(write_text_atomic(&dir.join("taken"), "one").is_err());
    assert_eq!(
        fs::read_dir(&dir.0).unwrap().count(),
        1,
        "the partial file is removed"
    );
}

/// ATM-673, audit C10: the state folder is its owner's only however it got there, and so are its private files,
/// a new one and one replaced over a file another user could read
#[cfg(unix)]
#[test]
fn the_state_folder_and_its_private_files_are_the_owners_only() {
    use super::super::{ensure_home, write_private_atomic};
    use std::os::unix::fs::PermissionsExt;
    let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let dir = Scratch::new();
    let home = dir.join("home");
    ensure_home(&home).unwrap();
    assert_eq!(mode(&home), 0o700, "a new folder");
    fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).unwrap();
    ensure_home(&home).unwrap();
    assert_eq!(
        mode(&home),
        0o700,
        "an existing one another user could read"
    );
    let file = home.join("x.json");
    write_private_atomic(&file, "one").unwrap();
    assert_eq!(mode(&file), 0o600, "a new file");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    write_private_atomic(&file, "two").unwrap();
    assert_eq!(mode(&file), 0o600, "one replaced");
    assert_eq!(fs::read_to_string(&file).unwrap(), "two");
}

#[test]
fn the_legacy_folder_moves_once_and_leaves_a_note() {
    let dir = Scratch::new();
    let (legacy, state) = (dir.join("legacy"), dir.join("state/com.solo-swe.atm"));
    fs::create_dir_all(legacy.join("skills/claude-code")).unwrap();
    fs::write(legacy.join("projects.json"), "{}").unwrap();
    fs::write(legacy.join("server.json"), "{}").unwrap();
    move_legacy_state(&legacy, &state);
    assert!(state.join("projects.json").exists() && state.join("server.json").exists());
    assert!(state.join("skills/claude-code").is_dir());
    let note = fs::read_to_string(legacy.join(MOVED_NOTE)).unwrap();
    // The new folder named as atm shows a path, `/` between every part (T-480, ATM-995)
    assert!(
        note.contains(&format!("\n{}\n", crate::PathText::shown(&state))),
        "{note}"
    );
    assert_eq!(
        fs::read_dir(&legacy).unwrap().count(),
        1,
        "only the note is left"
    );
    // A second run: the state folder exists, nothing moves again
    fs::write(legacy.join("projects.json"), "{\"again\": 1}").unwrap();
    move_legacy_state(&legacy, &state);
    assert_eq!(
        fs::read_to_string(state.join("projects.json")).unwrap(),
        "{}"
    );
}

/// T-501: with nothing set, the state folder is the platform's, which takes in the legacy folder in the environment's
/// home folder the first time; that state folder has it as its legacy folder from then on, and no other folder does
#[test]
fn the_platforms_state_folder_takes_in_the_legacy_folder_of_its_home() {
    let dir = Scratch::new();
    let home = dir.join("home");
    fs::create_dir_all(home.join(".agentic-task-manager")).unwrap();
    fs::write(home.join(".agentic-task-manager/projects.json"), "{}").unwrap();
    let env = FakeEnvironment::of(&[("HOME", home.to_str().unwrap())]);
    let state = super::super::state_dir_in(&env);
    assert_eq!(state, home.join(super::super::APP_ID));
    assert!(state.join("projects.json").is_file(), "moved");
    assert_eq!(
        super::super::legacy_folder_of(&state, &env),
        Some(home.join(".agentic-task-manager"))
    );
    assert_eq!(
        super::super::legacy_folder_of(&dir.join("other"), &env),
        None
    );
}

#[test]
fn nothing_moves_without_a_legacy_folder_or_into_an_existing_state_or_twice() {
    let dir = Scratch::new();
    let (legacy, state) = (dir.join("legacy"), dir.join("state"));
    move_legacy_state(&legacy, &state);
    assert!(!state.exists(), "no legacy folder: nothing made");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("projects.json"), "{}").unwrap();
    fs::create_dir_all(&state).unwrap();
    move_legacy_state(&legacy, &state);
    assert!(legacy.join("projects.json").exists() && !legacy.join(MOVED_NOTE).exists());
    // A legacy folder holding the note was moved already, by another atm
    fs::remove_dir_all(&state).unwrap();
    fs::write(legacy.join(MOVED_NOTE), "moved").unwrap();
    move_legacy_state(&legacy, &state);
    assert!(!state.exists());
}

/// A folder that can't be moved there (its parent a file) stays, with its content and no note
#[test]
fn a_legacy_folder_that_cant_be_moved_stays_as_it_is() {
    let dir = Scratch::new();
    let legacy = dir.join("legacy");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("projects.json"), "{}").unwrap();
    fs::write(dir.join("a-file"), "x").unwrap();
    move_legacy_state(&legacy, &dir.join("a-file/state"));
    assert!(legacy.join("projects.json").exists());
    assert!(!legacy.join(MOVED_NOTE).exists());
}
