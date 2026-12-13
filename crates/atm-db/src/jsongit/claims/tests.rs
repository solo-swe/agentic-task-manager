//! The claims store in a test's own task folder (outside git, where it lives in the task folder): read empty, written
//! and read back with the dashboard's snapshot, its sections as an old store wrote them, and one that can't be read.

use std::path::{Path, PathBuf};

use atm_common::{Claim, CoordinationRecord, TASK_DIR};
use serde_json::json;

use super::{
    claims_store_path, load_store, locked_with_claims, normalize, read_store,
    write_claims_snapshot, write_store,
};
use crate::jsongit::files::read_json;
use crate::jsongit::paths::{Paths, find_paths};
use crate::test_support::outside_git;
use atm_common::test_dir::TestDir;

fn claim_of(stored: serde_json::Value) -> Claim {
    serde_json::from_value(stored).expect("a claim")
}

fn task_folder(dir: &TestDir) -> Paths {
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    find_paths(dir.path(), &outside_git()).unwrap()
}

#[test]
fn paths_are_normalized_without_reading_links() {
    assert_eq!(
        normalize(Path::new("/a/b/../c/./d")),
        PathBuf::from("/a/c/d")
    );
    // A leading `.` is the only one a path keeps as a part
    assert_eq!(normalize(Path::new("./a")), PathBuf::from("a"));
}

#[test]
fn outside_git_the_store_is_in_the_task_folder_and_reads_empty() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    assert_eq!(
        claims_store_path(&paths),
        paths.dir.join("claims-store.json")
    );
    assert_eq!(read_store(&paths), CoordinationRecord::default());
}

/// In a repository the store is in the git common folder's `atm/`, shared by every worktree, and a change locks it
/// after the task folder
#[test]
fn in_a_repository_the_store_is_in_the_common_git_folder() {
    let dir = TestDir::new();
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    let script = std::sync::Arc::new(
        atm_fs::git::scripted::ScriptedGit::new()
            .answers(&["rev-parse", "--git-common-dir"], "./.git\n"),
    );
    let paths = Paths {
        git: crate::test_support::scripted(&script),
        ..find_paths(dir.path(), &outside_git()).unwrap()
    };
    let common = dir.path().join(".git").join("atm");
    assert_eq!(claims_store_path(&paths), common.join("claims.json"));
    std::fs::create_dir_all(&common).unwrap();
    let _locks = locked_with_claims(&paths).unwrap();
    assert!(common.join(".lock").is_dir() && paths.dir.join(".lock").is_dir());
}

#[test]
fn written_claims_are_read_back_with_a_snapshot_for_the_dashboard() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    let mut store = read_store(&paths);
    for task in ["T-2", "T-1"] {
        store.set_claim(
            &atm_common::TaskId::parse(task).unwrap(),
            &claim_of(json!({"task": task})),
        );
    }
    store.set_hint("archive", "2026-05-01");
    write_store(&paths, &store).unwrap();
    assert_eq!(read_store(&paths), store);
    assert_eq!(
        read_json(&claims_store_path(&paths)).unwrap(),
        json!(store),
        "the file holds the store as it serializes"
    );
    // The snapshot lists the claims by task, a claim without one first
    store.set_claim(
        &atm_common::TaskId::parse("odd").unwrap(),
        &claim_of(json!({})),
    );
    write_store(&paths, &store).unwrap();
    let snapshot = read_json(&paths.dir.join("claims.json")).unwrap();
    assert_eq!(
        snapshot["claims"],
        json!([{}, {"task": "T-1"}, {"task": "T-2"}])
    );
    assert!(snapshot["generated_at"].is_string());
    let _locks = locked_with_claims(&paths).unwrap();
    assert!(paths.dir.join(".lock").is_dir());
}

#[test]
fn an_old_stores_sections_are_read_as_a_store() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    std::fs::write(
        claims_store_path(&paths),
        json!({"claims": false, "completed": [], "waiting": [1], "resolved": {"T-1": {}}, "other": 1}).to_string(),
    )
    .unwrap();
    let store = load_store(&paths).unwrap();
    // A section that isn't an object is empty; the rest are kept, nothing else
    assert_eq!(
        json!(store),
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
        git: outside_git(),
    };
    let mut store = CoordinationRecord::default();
    store.set_claim(
        &atm_common::TaskId::parse("T-1").unwrap(),
        &claim_of(json!({"task": "T-1"})),
    );
    write_claims_snapshot(&paths, &store).unwrap();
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
        assert_eq!(read_store(&paths), CoordinationRecord::default());
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            bad,
            "left as it was"
        );
    }
}
