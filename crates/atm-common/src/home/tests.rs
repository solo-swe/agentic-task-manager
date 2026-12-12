//! The user's folders worked out without writing anything: a keyed file's name, the state folder as an environment
//! names it, and which state folder has a legacy one.

mod folders;

use std::path::Path;

use super::{
    APP_ID, absolute, home_dir, in_home, in_home_of, keyed_file_name, legacy_folder_of,
    platform_state_dir, state_dir, state_dir_in,
};
use crate::FakeEnvironment;

#[test]
fn a_keyed_file_is_named_by_its_keys_hash_whatever_the_key() {
    // SHA-256("") starts e3b0c44298fc1c14
    assert_eq!(keyed_file_name("", ".json"), "e3b0c44298fc1c14.json");
    let odd = keyed_file_name("/a/b\u{0}claude:1/../x", ".commits.json");
    assert_eq!(odd.len(), 16 + ".commits.json".len());
    assert!(odd[..16].chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(keyed_file_name("a", ".json"), keyed_file_name("b", ".json"));
}

#[test]
fn the_state_folder_is_named_by_the_identifier() {
    assert!(platform_state_dir().ends_with(APP_ID));
    assert!(absolute(Path::new("x")).is_absolute());
}

/// `~/<rest>` in the home folder; written as it is without one
#[test]
fn a_path_in_home_is_in_the_home_folder_if_there_is_one() {
    assert_eq!(
        in_home_of(Some("/home/ana".into()), ".x/y"),
        Path::new("/home/ana/.x/y")
    );
    assert_eq!(in_home_of(None, ".x/y"), Path::new("~/.x/y"));
}

/// The state folder as the process's environment names it (the unit tests' own, `ATM_STATE_DIR`)
#[test]
fn the_state_folder_is_the_processs_environments() {
    assert_eq!(state_dir(), state_dir_in(&crate::SystemEnvironment));
}

#[test]
fn the_state_folder_is_the_one_its_environment_sets_first() {
    let set = |vars: &[(&str, &str)]| state_dir_in(&FakeEnvironment::of(vars));
    // Absolute on every platform (`/s/atm` isn't on Windows)
    let s = std::env::temp_dir().join("s").join("atm");
    let h = std::env::temp_dir().join("h").join("atm");
    let (s_text, h_text) = (s.to_str().unwrap(), h.to_str().unwrap());
    assert_eq!(set(&[("ATM_STATE_DIR", s_text), ("ATM_HOME", h_text)]), s);
    assert_eq!(set(&[("ATM_HOME", h_text)]), h, "its older name");
    assert!(
        set(&[("ATM_STATE_DIR", "rel")]).is_absolute(),
        "from the current folder"
    );
    if let Some(home) = home_dir() {
        assert_eq!(
            set(&[("ATM_STATE_DIR", "~/st")]),
            home.join("st"),
            "a leading ~ is the home folder"
        );
        assert_eq!(in_home(".claude"), home.join(".claude"));
    }
}

/// T-501: only the platform's state folder looks at the legacy one; any other (a test's, an `ATM_STATE_DIR`) never.
/// Another folder is told apart by its path alone, so nothing is read
#[test]
fn only_the_platforms_state_folder_has_a_legacy_folder() {
    assert_eq!(legacy_folder_of(Path::new("/nowhere/other-home")), None);
    assert_eq!(legacy_folder_of(Path::new("relative")), None);
}
