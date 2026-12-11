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
    assert!(text.ends_with("}\n"), "{text}");
    let written: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(written["timeline_strip"], false);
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
