//! The JSON-in-git store's files watched in a git repository, for real.

use std::time::Duration;

use atm_common::TASK_DIR;

use super::{JsonGitStore, claims, paths};
use crate::Store;
use crate::subscription::{quiet, told};
use atm_common::test_dir::TestDir;

/// T-555: the store watches its own files: a change in its task file and in its claims store (in git's folder,
/// shared by the worktrees) is told, and nothing once the subscription is dropped
#[test]
fn a_subscription_tells_a_change_in_the_task_file_and_the_claims_store_until_dropped() {
    let dir = TestDir::new();
    let folder = dir.path().join(TASK_DIR);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("tasks.json"), "{\"tasks\": []}").unwrap();
    crate::git::Git::system()
        .ask(&["init", "-q"], dir.path())
        .expect("git");
    let store =
        JsonGitStore::new(paths::find_paths(dir.path(), &crate::git::Git::system()).unwrap());
    let claims = claims::claims_store_path(store.paths());
    let claims_folder = claims.parent().expect("a folder").to_path_buf();
    assert_ne!(
        claims_folder,
        store.paths().dir,
        "the claims store is git's"
    );
    std::fs::create_dir_all(&claims_folder).unwrap();
    let (on_change, received) = told();
    let subscription = store.subscribe(on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    std::fs::write(&store.paths().tasks, "{\"tasks\": [{\"id\": \"T-1\"}]}").unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the task file's change");
    // What else the file system says of that write, then the claims store
    let _ = quiet(&received);
    std::fs::write(&claims, "{}").unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the claims store's change");
    drop(subscription);
    std::thread::sleep(Duration::from_millis(100));
    std::fs::write(&store.paths().tasks, "{\"tasks\": []}").unwrap();
    assert!(quiet(&received), "nothing once dropped");
}
