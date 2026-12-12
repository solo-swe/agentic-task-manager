//! Where a project's task files are, in a test's own folders outside git: the root found above where atm runs, the
//! task folder's files, a task file left where an older atm kept it, and a task folder linked elsewhere refused.

use std::fs;

use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
use atm_common::{ARCHIVE_FILE, TASK_DIR, TASKS_FILE};

use super::{
    LegacyTaskFile, check_task_folder, find_paths, legacy_files, main_worktree, project_root,
};
use crate::test_support::outside_git;
use atm_common::test_dir::TestDir;

#[test]
fn outside_git_the_root_is_the_nearest_folder_with_a_task_folder() {
    let project = TestDir::new();
    fs::create_dir_all(project.path().join(TASK_DIR)).unwrap();
    let deep = project.path().join("a/b");
    fs::create_dir_all(&deep).unwrap();
    let paths = find_paths(&deep, &outside_git()).unwrap();
    assert_eq!(
        fs::canonicalize(&paths.root).unwrap(),
        fs::canonicalize(project.path()).unwrap()
    );
    assert_eq!(paths.tasks, paths.root.join(TASK_DIR).join(TASKS_FILE));
    assert_eq!(paths.archive(), paths.dir.join(ARCHIVE_FILE));
    assert_eq!(paths.inbox(), paths.dir.join(INBOX_FILE));
    assert_eq!(paths.inbox_archive(), paths.dir.join(INBOX_ARCHIVE_FILE));
}

/// git answering `rev-parse` with each `(query, answer)`, in whatever folder it is asked
fn git_answering(answers: &[(&str, &str)]) -> crate::git::Git {
    let mut script = atm_fs::git::scripted::ScriptedGit::new();
    for (query, answer) in answers {
        script = script.answers(&["rev-parse", query], answer);
    }
    crate::test_support::scripted(&std::sync::Arc::new(script))
}

/// In git, the root is git's top level, however deep atm runs, a task folder there or not
#[test]
fn in_git_the_root_is_gits_top_level() {
    let repo = TestDir::new();
    let deep = repo.path().join("src/lib");
    fs::create_dir_all(&deep).unwrap();
    let top = repo.path().display().to_string();
    let git = git_answering(&[("--show-toplevel", &top)]);
    assert_eq!(project_root(&deep, &git), repo.path());
}

/// A submodule without a task folder of its own works on its superproject's tasks (ATM-583): the nearest one up the
/// chain that has a task folder; none on the chain has one, the submodule itself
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
    // No task folder anywhere: the chain is followed to the bound, then the submodule is its own root
    assert_eq!(project_root(&lib, &git), lib);
    fs::create_dir_all(outer.path().join(TASK_DIR)).unwrap();
    let git = git_answering(&[
        ("--show-toplevel", &lib_text),
        ("--show-superproject-working-tree", &outer_text),
    ]);
    assert_eq!(project_root(&lib, &git), outer.path());
    // With a task folder of its own, the submodule is the project
    fs::create_dir_all(lib.join(TASK_DIR)).unwrap();
    assert_eq!(project_root(&lib, &git), lib);
    // Not a submodule (git answers nothing, or an empty line): itself
    let alone = TestDir::new();
    let alone_text = alone.path().display().to_string();
    let git = git_answering(&[
        ("--show-toplevel", &alone_text),
        ("--show-superproject-working-tree", ""),
    ]);
    assert_eq!(project_root(alone.path(), &git), alone.path());
}

/// The main worktree is the folder of the clone's `.git` (its common folder); a linked worktree's is the main one's,
/// and a common folder not named `.git` (a bare clone's) leaves the root as it is
#[test]
fn the_main_worktree_is_the_folder_of_the_clones_git_folder() {
    // Absolute on every platform (`/work` has no drive on Windows, where atm would give it the current one: ATM-988)
    let work = std::env::temp_dir().join("work");
    let root = work.join("linked");
    let git = git_answering(&[("--git-common-dir", "../main/.git")]);
    assert_eq!(main_worktree(&root, &git), work.join("main"));
    let git = git_answering(&[("--git-common-dir", ".git")]);
    assert_eq!(main_worktree(&root, &git), root);
    let bare = std::env::temp_dir().join("srv").join("repo.git");
    let git = git_answering(&[("--git-common-dir", &bare.display().to_string())]);
    assert_eq!(main_worktree(&root, &git), root);
}

#[test]
fn an_old_projects_root_is_the_folder_with_docs_tasks_json() {
    let project = TestDir::new();
    fs::create_dir_all(project.path().join("docs")).unwrap();
    fs::write(project.path().join("docs").join(TASKS_FILE), "{}").unwrap();
    fs::create_dir_all(project.path().join("src")).unwrap();
    assert_eq!(
        project_root(&project.path().join("src"), &outside_git()),
        project.path()
    );
}

#[test]
fn without_a_task_folder_the_root_is_where_atm_runs() {
    let folder = TestDir::new();
    assert_eq!(project_root(folder.path(), &outside_git()), folder.path());
    assert_eq!(
        main_worktree(folder.path(), &outside_git()),
        folder.path(),
        "outside git: itself"
    );
}

#[test]
fn a_task_file_left_where_an_older_atm_kept_it_is_found_with_its_dashboard() {
    let project = TestDir::new();
    assert_eq!(legacy_files(project.path()), None);
    fs::write(project.path().join(TASKS_FILE), "{}").unwrap();
    assert_eq!(
        legacy_files(project.path()),
        Some(LegacyTaskFile {
            tasks: project.path().join(TASKS_FILE),
            dashboard: None
        })
    );
    // docs/ first, its dashboard beside it
    fs::create_dir_all(project.path().join("docs")).unwrap();
    fs::write(project.path().join("docs").join(TASKS_FILE), "{}").unwrap();
    fs::write(project.path().join("docs/tasks-dashboard.html"), "").unwrap();
    assert_eq!(
        legacy_files(project.path()),
        Some(LegacyTaskFile {
            tasks: project.path().join("docs").join(TASKS_FILE),
            dashboard: Some(project.path().join("docs/tasks-dashboard.html"))
        })
    );
}

#[test]
fn a_task_folder_not_there_yet_passes_its_checks() {
    let project = TestDir::new();
    assert!(check_task_folder(project.path(), &project.path().join(TASK_DIR)).is_ok());
}

#[cfg(unix)]
#[test]
fn a_symlinked_task_folder_or_file_is_refused() {
    use std::os::unix::fs::symlink;
    let project = TestDir::new();
    let elsewhere = TestDir::new();
    symlink(elsewhere.path(), project.path().join(TASK_DIR)).unwrap();
    let error = check_task_folder(project.path(), &project.path().join(TASK_DIR)).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("is a symlink; atm works only on a real folder inside the project")
    );

    let other = TestDir::new();
    let dir = other.path().join(TASK_DIR);
    fs::create_dir(&dir).unwrap();
    symlink(elsewhere.path().join("x"), dir.join(TASKS_FILE)).unwrap();
    let error = check_task_folder(other.path(), &dir).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("is a symlink; atm reads and writes only regular files there")
    );

    // The inbox and its archive too (ATM-759, I6)
    for name in [INBOX_FILE, INBOX_ARCHIVE_FILE] {
        let one = TestDir::new();
        let dir = one.path().join(TASK_DIR);
        fs::create_dir(&dir).unwrap();
        symlink(elsewhere.path().join("x"), dir.join(name)).unwrap();
        assert!(
            check_task_folder(one.path(), &dir)
                .unwrap_err()
                .to_string()
                .contains(name),
            "{name}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_task_folder_reached_through_a_linked_parent_outside_the_project_is_refused() {
    use std::os::unix::fs::symlink;
    let project = TestDir::new();
    let elsewhere = TestDir::new();
    fs::create_dir_all(elsewhere.path().join(TASK_DIR)).unwrap();
    symlink(elsewhere.path(), project.path().join("linked")).unwrap();
    let error = check_task_folder(
        project.path(),
        &project.path().join("linked").join(TASK_DIR),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("leads outside the project"),
        "{error}"
    );
}
