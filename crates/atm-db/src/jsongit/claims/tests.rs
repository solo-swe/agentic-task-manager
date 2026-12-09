//! The claims store in a test's own task folder (outside git, where it lives in the task folder): read empty, written
//! and read back with the dashboard's snapshot, its sections as an old store wrote them, and one that can't be read.

use std::path::{Path, PathBuf};

use atm_common::TASK_DIR;
use serde_json::json;

use super::{
    claims_store_path, load_store, locked_with_claims, normalize, read_store,
    write_claims_snapshot, write_store,
};
use crate::jsongit::files::read_json;
use crate::jsongit::paths::{Paths, find_paths};
use crate::test_dir::TestDir;

fn task_folder(dir: &TestDir) -> Paths {
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    find_paths(dir.path()).unwrap()
}

#[test]
fn paths_are_normalized_without_reading_links() {
    assert_eq!(
        normalize(Path::new("/a/b/../c/./d")),
        PathBuf::from("/a/c/d")
    );
}

#[test]
fn outside_git_the_store_is_in_the_task_folder_and_reads_empty() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    assert_eq!(
        claims_store_path(&paths),
        paths.dir.join("claims-store.json")
    );
    let store = read_store(&paths);
    assert_eq!(
        store.keys().collect::<Vec<_>>(),
        ["claims", "completed", "waiting", "resolved", "hints"]
    );
    assert!(store.values().all(|v| v == &json!({})));
}

#[test]
fn written_claims_are_read_back_with_a_snapshot_for_the_dashboard() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    let mut store = read_store(&paths);
    store.insert(
        "claims".into(),
        json!({"T-2": {"task": "T-2"}, "T-1": {"task": "T-1"}}),
    );
    write_store(&paths, &store).unwrap();
    assert_eq!(read_store(&paths)["claims"]["T-1"], json!({"task": "T-1"}));
    let snapshot = read_json(&paths.dir.join("claims.json")).unwrap();
    assert_eq!(
        snapshot["claims"],
        json!([{"task": "T-1"}, {"task": "T-2"}])
    );
    let _locks = locked_with_claims(&paths).unwrap();
    assert!(paths.dir.join(".lock").is_dir());
}

#[test]
fn an_old_stores_sections_read_as_python_read_them() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    std::fs::write(
        claims_store_path(&paths),
        json!({"claims": false, "completed": [], "waiting": [1], "resolved": {"T-1": {}}, "other": 1}).to_string(),
    )
    .unwrap();
    let store = load_store(&paths).unwrap();
    // Falsy claims and completed are empty; a section that isn't an object is empty; the rest are kept, nothing else
    assert_eq!(
        serde_json::Value::Object(store),
        json!({"claims": {}, "completed": {}, "waiting": {}, "resolved": {"T-1": {}}, "hints": {}})
    );
}

#[test]
fn without_a_task_folder_there_is_no_snapshot_to_write() {
    let dir = TestDir::new();
    let paths = Paths {
        root: dir.path().to_path_buf(),
        dir: dir.path().join(TASK_DIR),
        tasks: dir.path().join(TASK_DIR).join("tasks.json"),
    };
    write_claims_snapshot(&paths, Some(&json!({"T-1": {"task": "T-1"}}))).unwrap();
    assert!(!paths.dir.exists());
}

/// ATM-674, audit R9: a store that is there but can't be read is an error for a change, and reads as empty for a
/// look; one not there yet is empty for both
#[test]
fn an_unreadable_store_refuses_a_change_and_reads_as_empty() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    assert_eq!(load_store(&paths).unwrap(), read_store(&paths));
    let file = claims_store_path(&paths);
    for bad in ["{\"claims\": {\"T-1\"", "[]", ""] {
        std::fs::write(&file, bad).unwrap();
        let error = load_store(&paths).unwrap_err().to_string();
        assert!(error.contains("can't be read"), "{bad:?}: {error}");
        assert_eq!(read_store(&paths)["claims"], json!({}));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            bad,
            "left as it was"
        );
    }
}
