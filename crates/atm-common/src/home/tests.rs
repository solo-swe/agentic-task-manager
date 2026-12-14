//! The user's folders worked out without writing anything: a keyed file's name, the state folder as an environment
//! names it, and which state folder has a legacy one.

mod folders;

use std::path::Path;

use super::{
    APP_ID, absolute, expand, in_home_of, is_platform_state_dir, keyed_file_name, legacy_folder_of,
    platform_state_dir, state_dir_in,
};
use crate::test_path::{absolute as made_up, absolute_text as made_up_text};
use crate::{Environment, FakeEnvironment, PathText};

#[test]
fn a_keyed_file_is_named_by_its_keys_hash_whatever_the_key() {
    // SHA-256("") starts e3b0c44298fc1c14
    assert_eq!(keyed_file_name("", ".json"), "e3b0c44298fc1c14.json");
    let odd = keyed_file_name("/a/b\u{0}claude:1/../x", ".commits.json");
    assert_eq!(odd.len(), 16 + ".commits.json".len());
    assert!(odd[..16].chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(keyed_file_name("a", ".json"), keyed_file_name("b", ".json"));
}

/// A platform that names a data folder, and nothing else
struct Platform;

impl Environment for Platform {
    fn var(&self, _: &str) -> Option<String> {
        None
    }
    fn config_folder(&self) -> Option<std::path::PathBuf> {
        None
    }
    fn data_folder(&self) -> Option<std::path::PathBuf> {
        Some(made_up("data"))
    }
    fn platform_home_folder(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// The platform's data folder's, else the home folder's, else `~/…` as written: named by the identifier
#[test]
fn the_platforms_state_folder_is_named_by_the_identifier_in_its_folder() {
    assert_eq!(platform_state_dir(&Platform), made_up("data").join(APP_ID));
    assert_eq!(Platform.var("HOME"), None);
    assert_eq!(Platform.config_folder(), None);
    assert_eq!(Platform.platform_home_folder(), None);
    assert_eq!(
        platform_state_dir(&FakeEnvironment::of(&[("HOME", &made_up_text("home/ana"))])),
        made_up("home/ana").join(APP_ID)
    );
    assert_eq!(
        platform_state_dir(&FakeEnvironment::default()),
        Path::new("~").join(APP_ID)
    );
    assert!(absolute(Path::new("x")).is_absolute());
}

/// `~/<rest>` in the home folder; written as it is without one
#[test]
fn a_path_in_home_is_in_the_home_folder_if_there_is_one() {
    let home = made_up("home/ana");
    assert_eq!(in_home_of(Some(&home), ".x/y"), home.join(".x/y"));
    assert_eq!(in_home_of(None, ".x/y"), Path::new("~/.x/y"));
    assert_eq!(expand(Path::new("~/st"), Some(&home)), home.join("st"));
    assert_eq!(expand(Path::new("~/st"), None), Path::new("~/st"));
    assert_eq!(expand(Path::new("st/~"), Some(&home)), Path::new("st/~"));
}

#[test]
fn the_state_folder_is_the_one_its_environment_sets_first() {
    let set = |vars: &[(&str, &str)]| state_dir_in(&FakeEnvironment::of(vars));
    let (state, older) = (made_up_text("s/atm"), made_up_text("h/atm"));
    assert_eq!(
        set(&[
            ("ATM_STATE_DIR", state.as_str()),
            ("ATM_HOME", older.as_str())
        ]),
        made_up("s/atm")
    );
    assert_eq!(
        set(&[("ATM_HOME", older.as_str())]),
        made_up("h/atm"),
        "its older name"
    );
    assert!(
        set(&[("ATM_STATE_DIR", "rel")]).is_absolute(),
        "from the current folder"
    );
    let home = std::env::temp_dir().join("home");
    assert_eq!(
        set(&[("ATM_STATE_DIR", "~/st"), ("HOME", home.to_str().unwrap())]),
        home.join("st"),
        "a leading ~ is the home folder"
    );
}

/// T-501: only the platform's state folder looks at the legacy one; any other (a test's, an `ATM_STATE_DIR`) never.
/// Another folder is told apart by its path alone, so nothing is read
#[test]
fn only_the_platforms_state_folder_has_a_legacy_folder() {
    let home = made_up_text("nowhere/home");
    let env = FakeEnvironment::of(&[("HOME", &home)]);
    assert_eq!(legacy_folder_of(&made_up("nowhere/other-home"), &env), None);
    assert_eq!(legacy_folder_of(Path::new("relative"), &env), None);
    let platform = made_up("nowhere/home").join(APP_ID);
    let overridden =
        FakeEnvironment::of(&[("HOME", &home), ("ATM_HOME", &made_up_text("elsewhere"))]);
    assert_eq!(legacy_folder_of(&platform, &overridden), None);
    assert_eq!(
        legacy_folder_of(&Path::new("~").join(APP_ID), &FakeEnvironment::default()),
        None,
        "no home folder, no legacy folder"
    );
}

/// ATM-1033: the platform's state folder, unless a variable moves it; a folder named in the config file is another
#[test]
fn the_platforms_state_folder_is_the_one_no_variable_moved() {
    let home = made_up_text("nowhere/home");
    let env = FakeEnvironment::of(&[("HOME", &home)]);
    let platform = made_up("nowhere/home").join(APP_ID);
    assert!(is_platform_state_dir(&platform, &env));
    assert!(!is_platform_state_dir(&made_up("nowhere/other"), &env));
    for variable in ["ATM_STATE_DIR", "ATM_HOME"] {
        let moved = FakeEnvironment::of(&[("HOME", &home), (variable, &platform.shown())]);
        assert!(
            !is_platform_state_dir(&platform, &moved),
            "{variable} set, even to the same folder"
        );
    }
}
