//! The file backend's own cases: where its file is, and that it is written whole, readable by its owner only, in a
//! state folder made when there is none. What every backend promises is `customization_store::tests`.

use atm_common::Customization;
use atm_common::test_dir::TestDir;

use super::{CUSTOMIZATION_FILE, FileCustomizationStore};
use crate::customization_store::CustomizationStore;

#[test]
fn a_change_writes_the_file_in_a_state_folder_made_for_it() {
    let dir = TestDir::new();
    let home = dir.path().join("state");
    let store = FileCustomizationStore::at(&home);
    store
        .update(None, &mut |record| record.set(&Customization::default()))
        .unwrap();

    let text = std::fs::read_to_string(home.join(CUSTOMIZATION_FILE)).unwrap();
    assert!(
        text.lines().any(|line| line == "timeline_strip = false"),
        "{text}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.join(CUSTOMIZATION_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// `customization.json`, an earlier atm's, is moved to config the first time it is read
#[test]
fn an_earlier_atms_json_file_is_moved_to_config() {
    let dir = TestDir::new();
    let json = dir.path().join("customization.json");
    std::fs::write(&json, r#"{"timeline_strip":true,"pills":"hidden"}"#).unwrap();
    let store = FileCustomizationStore::at(dir.path());
    assert!(store.customization().0.customization().timeline_strip);
    assert!(!json.exists());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(CUSTOMIZATION_FILE)).unwrap(),
        "pills = hidden\ntimeline_strip = true\n"
    );
}

#[test]
fn a_state_folder_that_cant_be_made_is_the_stores_failure() {
    let dir = TestDir::new();
    // A file where the state folder would be
    let home = dir.path().join("state");
    std::fs::write(&home, "").unwrap();
    let store = FileCustomizationStore::at(&home);
    let failed = store
        .update(None, &mut |record| record.set(&Customization::default()))
        .unwrap_err();
    assert!(
        matches!(failed, atm_common::Error::Failed { .. }),
        "{failed}"
    );
}
