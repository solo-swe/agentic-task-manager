//! The store's working copies as it serves them: atm-fs's worktrees (its own tests read them from git's folder), each
//! with its folder as shown; none outside git.

use std::path::Path;

use atm_common::PathText;
use serde_json::json;

use super::worktrees;
use crate::working::WorkingCopy;
use atm_common::test_dir::TestDir;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn each_worktree_is_served_with_its_folder_shown_its_branch_and_whether_it_is_the_main_one() {
    let dir = TestDir::new();
    assert_eq!(worktrees(dir.path()), Vec::<WorkingCopy>::new());
    let root = dir.path().join("repo");
    let git = root.join(".git");
    write(&git.join("HEAD"), "ref: refs/heads/main\n");
    let linked = dir.path().join("b");
    std::fs::create_dir_all(&linked).unwrap();
    let admin = git.join("worktrees").join("b");
    write(
        &admin.join("gitdir"),
        &format!("{}\n", linked.join(".git").display()),
    );
    write(&admin.join("HEAD"), "ref: refs/heads/feature-b\n");
    assert_eq!(
        json!(worktrees(&root)),
        json!([
            json!({"path": root.shown(), "branch": "main", "main": true}),
            json!({"path": linked.shown(), "branch": "feature-b", "main": false}),
        ])
    );
}
