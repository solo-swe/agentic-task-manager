use std::fs;
use std::sync::Arc;

use atm_common::TASK_DIR;
use atm_common::test_dir::TestDir;
use atm_fs::git::Git;
use atm_fs::git::scripted::ScriptedGit;

use super::{main_worktree, project_root};
use crate::git::test_support::scripted;

fn git_answering(answers: &[(&str, &str)]) -> Git {
    let mut script = ScriptedGit::new();
    for (query, answer) in answers {
        script = script.answers(&["rev-parse", query], answer);
    }
    scripted(&Arc::new(script))
}

fn outside_git() -> Git {
    git_answering(&[])
}

#[test]
fn outside_git_the_root_is_the_nearest_folder_with_a_task_folder() {
    let project = TestDir::new();
    fs::create_dir_all(project.path().join(TASK_DIR)).unwrap();
    let deep = project.path().join("a/b");
    fs::create_dir_all(&deep).unwrap();
    let root = project_root(&deep, &outside_git());
    assert_eq!(root, project.path());
    assert_eq!(
        main_worktree(&root, &outside_git()),
        root,
        "outside git: itself"
    );
}

#[test]
fn without_a_task_folder_the_root_is_where_atm_runs() {
    let folder = TestDir::new();
    assert_eq!(project_root(folder.path(), &outside_git()), folder.path());
}

#[test]
fn in_git_the_root_is_gits_top_level() {
    let repo = TestDir::new();
    let deep = repo.path().join("src/lib");
    fs::create_dir_all(&deep).unwrap();
    let top = repo.path().display().to_string();
    let git = git_answering(&[("--show-toplevel", &top)]);
    assert_eq!(project_root(&deep, &git), repo.path());
}

#[test]
fn a_submodule_without_tasks_uses_the_nearest_superproject_with_them() {
    let outer = TestDir::new();
    let lib = outer.path().join("lib");
    fs::create_dir_all(&lib).unwrap();
    let outer_text = outer.path().display().to_string();
    let lib_text = lib.display().to_string();
    let git = git_answering(&[
        ("--show-toplevel", &lib_text),
        ("--show-superproject-working-tree", &outer_text),
    ]);
    assert_eq!(project_root(&lib, &git), lib);
    fs::create_dir_all(outer.path().join(TASK_DIR)).unwrap();
    assert_eq!(project_root(&lib, &git), outer.path());
    fs::create_dir_all(lib.join(TASK_DIR)).unwrap();
    assert_eq!(project_root(&lib, &git), lib);
    let alone = TestDir::new();
    let alone_text = alone.path().display().to_string();
    let git = git_answering(&[
        ("--show-toplevel", &alone_text),
        ("--show-superproject-working-tree", ""),
    ]);
    assert_eq!(project_root(alone.path(), &git), alone.path());
}

#[test]
fn the_main_worktree_is_the_folder_of_the_clones_git_folder() {
    let root = atm_common::test_path::absolute("work/linked");
    let root = root.as_path();
    let git = git_answering(&[("--git-common-dir", "../main/.git")]);
    assert_eq!(
        main_worktree(root, &git),
        atm_common::test_path::absolute("work/main")
    );
    let git = git_answering(&[("--git-common-dir", ".git")]);
    assert_eq!(main_worktree(root, &git), root);
    let bare = atm_common::test_path::absolute_text("srv/repo.git");
    let git = git_answering(&[("--git-common-dir", &bare)]);
    assert_eq!(main_worktree(root, &git), root);
}
