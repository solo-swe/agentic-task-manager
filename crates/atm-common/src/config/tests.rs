//! The config file's lines, its keys and their variables, where the file is, and what is refused, in a folder of the
//! test's own (never the user's: a `FakeEnvironment` names no config folder).

use std::path::Path;

use super::{ConfigFile, ConfigValues, valid_key, variable_name};
use crate::scratch::Scratch;
use crate::{Error, FakeEnvironment};

#[test]
fn a_file_is_key_value_lines_with_blank_lines_and_comments_between() {
    let values = ConfigValues::parse(
        "# where atm keeps its state\n\n  state.dir =  ~/atm-state  \nworkspaces.store=files\nempty =\nurl = a=b\n",
    )
    .unwrap();
    assert_eq!(values.get("state.dir"), Some("~/atm-state"));
    assert_eq!(values.get("workspaces.store"), Some("files"));
    assert_eq!(values.get("url"), Some("a=b"), "split at the first =");
    assert_eq!(values.get("empty"), None, "empty is unset");
    assert_eq!(values.get("other"), None);
    assert_eq!(ConfigValues::parse("").unwrap(), ConfigValues::default());
    assert_eq!(
        values.keys().collect::<Vec<_>>(),
        ["empty", "state.dir", "url", "workspaces.store"]
    );
    assert_eq!(
        values.unknown_keys(&["state.dir", "workspaces.store"]),
        ["empty", "url"]
    );
}

#[test]
fn a_line_that_isnt_one_is_refused_by_its_number() {
    for (text, refused) in [
        ("a = 1\njust words\n", "line 2: not `key = value`"),
        ("State.Dir = x", "line 1: \"State.Dir\" isn't a key"),
        ("= x", "line 1: \"\" isn't a key"),
        ("a..b = x", "isn't a key"),
        ("a = 1\n# c\na = 2", "line 3: a is given on line 1 already"),
    ] {
        let error = ConfigValues::parse(text).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{text}");
        assert!(error.to_string().contains(refused), "{text}: {error}");
    }
}

#[test]
fn a_key_is_dotted_words_and_its_variable_is_atm_and_capitals() {
    for (key, ok) in [
        ("state.dir", true),
        ("backend.acme-jira.url", true),
        ("a_1", true),
        ("", false),
        (".a", false),
        ("a.", false),
        ("A", false),
        ("a b", false),
        ("é", false),
    ] {
        assert_eq!(valid_key(key), ok, "{key:?}");
    }
    assert_eq!(variable_name("state.dir"), "ATM_STATE_DIR");
    assert_eq!(
        variable_name("backend.acme-jira.url"),
        "ATM_BACKEND_ACME_JIRA_URL"
    );
}

#[test]
fn parameters_are_values_too_and_their_keys_checked() {
    let values = ConfigValues::of(&[("state.dir", "/s")]).unwrap();
    assert_eq!(values.get("state.dir"), Some("/s"));
    assert!(matches!(
        ConfigValues::of(&[("Bad", "x")]),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn the_file_is_the_one_atm_config_names_and_none_is_empty() {
    let dir = Scratch::new();
    // Absolute on every platform (a drive on Windows: ATM-994)
    let absolute = crate::test_path::absolute_text("abs");
    let file = dir.with_file(
        "conf/atm.conf",
        &format!("state.dir = state\nhome.dir = ~/x\nabs = {absolute}\n"),
    );
    let named = FakeEnvironment::of(&[("ATM_CONFIG", file.to_str().unwrap())]);
    let config = ConfigFile::read_in(&named).unwrap();
    assert_eq!(config.file.as_deref(), Some(file.as_path()));
    let home = crate::test_path::absolute("home/ana");
    let home = home.as_path();
    assert_eq!(
        config.path("state.dir", Some(home)),
        Some(dir.join("conf/state")),
        "from the file's folder"
    );
    assert_eq!(
        config.path("abs", Some(home)).as_deref(),
        Some(Path::new(&absolute))
    );
    assert_eq!(config.path("home.dir", Some(home)), Some(home.join("x")));
    assert_eq!(
        config.path("home.dir", None),
        Some(dir.join("conf/~/x")),
        "without a home folder, ~ is a folder's name"
    );
    assert_eq!(config.path("other", Some(home)), None);
    // A file that isn't there is empty; an environment with no config folder names none
    let missing = FakeEnvironment::of(&[("ATM_CONFIG", dir.join("none").to_str().unwrap())]);
    assert_eq!(
        ConfigFile::read_in(&missing).unwrap().values,
        ConfigValues::default()
    );
    assert_eq!(
        ConfigFile::read_in(&FakeEnvironment::default()).unwrap(),
        ConfigFile::default()
    );
}

#[test]
fn a_file_that_cant_be_read_as_one_is_refused_naming_it() {
    let dir = Scratch::new();
    let broken = dir.with_file("broken", "no equals sign\n");
    let large = dir.with_file("large", &"# x\n".repeat(20_000));
    for (file, refused) in [
        (broken, "line 1: not `key = value`"),
        (large, "too large"),
        (dir.join(""), "not a file"),
    ] {
        let environment = FakeEnvironment::of(&[("ATM_CONFIG", file.to_str().unwrap())]);
        let error = ConfigFile::read_in(&environment).unwrap_err().to_string();
        assert!(error.contains(refused), "{error}");
    }
}
