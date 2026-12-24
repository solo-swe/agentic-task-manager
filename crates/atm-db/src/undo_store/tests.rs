use atm_common::test_dir::TestDir;

use super::*;

/// Both backends keep the text a change gives, and nothing when it refuses
fn keeps_and_refuses(store: &dyn UndoStore) {
    assert_eq!(store.text(), "");
    store.update(&mut |text| Ok(format!("{text}one"))).unwrap();
    store.update(&mut |text| Ok(format!("{text},two"))).unwrap();
    assert_eq!(store.text(), "one,two");
    let refused = store.update(&mut |_| Err(Error::Refused("no".into())));
    assert_eq!(refused, Err(Error::Refused("no".into())));
    assert_eq!(store.text(), "one,two");
}

#[test]
fn the_file_keeps_the_text_in_the_state_folder() {
    let dir = TestDir::new();
    let home = dir.path().join("state");
    let store = FileUndoStore::at(&home);
    keeps_and_refuses(&store);
    assert_eq!(
        std::fs::read_to_string(home.join(UNDO_FILE)).unwrap(),
        "one,two"
    );
    // Another store of the same folder reads what the first kept
    assert_eq!(FileUndoStore::at(&home).text(), "one,two");
}

#[test]
fn memory_keeps_the_text_as_the_file_would() {
    keeps_and_refuses(&MemoryUndoStore::default());
}
