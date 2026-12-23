//! A state file is config: read as none when it isn't there, refused when it isn't config, written whole; an earlier
//! atm's JSON file is moved to it once, or moved aside when it can't be read.

use super::{config_or_default, move_to_config, read_config, write_config};
use atm_common::ConfigValues;
use atm_common::test_dir::TestDir;

fn config(pairs: &[(&str, &str)]) -> ConfigValues {
    ConfigValues::of(pairs).unwrap()
}

#[test]
fn a_state_file_is_read_and_written_as_config() {
    let dir = TestDir::new();
    let file = dir.path().join("folder/state.conf");
    assert_eq!(read_config(&file).unwrap(), None);
    write_config(&file, &config(&[("a.b", "1")])).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a.b = 1\n");
    assert_eq!(read_config(&file).unwrap(), Some(config(&[("a.b", "1")])));
    std::fs::write(&file, "not config").unwrap();
    assert!(read_config(&file).is_err());
    assert_eq!(config_or_default(&file), ConfigValues::default());
}

#[test]
fn a_json_file_is_moved_to_config_once_or_moved_aside() {
    let dir = TestDir::new();
    let (json, file) = (dir.path().join("state.json"), dir.path().join("state.conf"));
    let convert = |text: &str| (text == "{}").then(|| config(&[("moved", "yes")]));
    move_to_config(&json, &file, convert);
    assert!(!file.exists(), "nothing to move");
    std::fs::write(&json, "{}").unwrap();
    move_to_config(&json, &file, convert);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "moved = yes\n");
    assert!(!json.exists());
    std::fs::write(&json, "{}").unwrap();
    move_to_config(&json, &file, convert);
    assert!(json.exists(), "a config file there already wins");
    std::fs::remove_file(&file).unwrap();
    std::fs::write(&json, "[").unwrap();
    move_to_config(&json, &file, convert);
    assert!(!file.exists() && !json.exists());
    let aside: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        aside
            .iter()
            .any(|name| name.starts_with("state.json.damaged-")),
        "{aside:?}"
    );
}
