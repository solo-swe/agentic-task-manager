//! Committing with a scripted git: the paths named checked (the whole tree, outside, a folder, a file git doesn't
//! know), the changes under a folder read from `git status`, and a commit's steps.

use std::sync::Arc;

use crate::GitVcs;
use crate::git::test_support::vcs;
use atm_fs::git::scripted::ScriptedGit;

const LITERAL: &str = "--literal-pathspecs";

fn known(file: &str) -> Vec<&str> {
    vec![LITERAL, "ls-files", "--error-unmatch", "--", file]
}

fn status(folder: &str) -> Vec<&str> {
    vec![
        LITERAL,
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=all",
        "--",
        folder,
    ]
}

#[test]
fn a_name_that_would_stage_the_whole_tree_or_is_outside_is_refused_before_git_is_asked() {
    let git = Arc::new(ScriptedGit::new());
    let vcs = vcs(&git);
    for name in [".", "-A", "--all", "-u", ":/", "*", ":(glob)*.rs"] {
        let refused = vcs
            .paths(&[name.to_string()], None)
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains("would stage the whole tree"),
            "{name}: {refused}"
        );
    }
    let outside = vcs.paths(&["../elsewhere.txt".into()], None).unwrap_err();
    assert_eq!(
        outside.to_string(),
        "../elsewhere.txt is outside the repository"
    );
    assert_eq!(git.asked_args(), Vec::<Vec<String>>::new());
}

#[test]
fn a_missing_file_is_named_only_when_git_knows_it_and_each_once() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&known("staged.txt"), "staged.txt\n")
            .answers(&["cat-file", "-e", "HEAD:removed.txt"], ""),
    );
    let vcs = vcs(&git);
    let names = ["staged.txt", "removed.txt", "staged.txt"].map(String::from);
    assert_eq!(
        vcs.paths(&names, None).unwrap(),
        ["staged.txt", "removed.txt"]
    );
    let refused = vcs.paths(&["never.txt".into()], None).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "never.txt: no such file, and git doesn't track it"
    );
}

#[test]
fn a_folder_is_refused_and_a_file_there_is_named_from_where_atm_runs() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file("src/a.rs", "a");
    let root = dir.path();
    let vcs = GitVcs::with_git(
        root,
        crate::git::test_support::scripted(&Arc::new(ScriptedGit::new())),
    );
    let refused = vcs.paths(&["src".into()], None).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "src is a directory: name the files in it"
    );
    assert_eq!(
        vcs.paths(&["a.rs".into()], Some(&root.join("src")))
            .unwrap(),
        ["src/a.rs"]
    );
    // --dir names a folder, never a file
    let file = vcs.changes_under(&["src/a.rs".into()], None).unwrap_err();
    assert_eq!(
        file.to_string(),
        "--dir src/a.rs is a file: name it with --file"
    );
}

/// A link to `target` at `link`: a symlinked folder (on Windows, a directory symlink, which GitHub's runners may make).
fn link_folder(target: &std::path::Path, link: &std::path::Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).expect("a symlink");
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(target, link).expect("a directory symlink");
}

/// A project opened through a link (macOS's `/var` is one) compares a file named through either spelling with its root
/// resolved, as the file's path is: inside, never "outside the repository" (ATM-998, CR-348's mechanism R)
#[test]
fn a_project_opened_through_a_link_has_its_files_inside_it_whichever_way_they_are_named() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file("real/src/a.rs", "a");
    let real = dir.path().join("real");
    let linked = dir.path().join("linked");
    link_folder(&real, &linked);
    let git = Arc::new(ScriptedGit::new());
    for (root, cwd) in [
        (&linked, linked.join("src")),
        (&linked, real.join("src")),
        (&real, linked.join("src")),
    ] {
        let vcs = GitVcs::with_git(root, crate::git::test_support::scripted(&git));
        assert_eq!(
            vcs.paths(&["a.rs".into()], Some(&cwd)).unwrap(),
            ["src/a.rs"],
            "root {}, run from {}",
            root.display(),
            cwd.display()
        );
        let folder = vcs.changes_under(&["..".into()], Some(&cwd)).unwrap_err();
        assert!(
            folder.to_string().contains("not the repository itself"),
            "{folder}"
        );
    }
}

#[test]
fn the_changes_under_a_folder_are_what_git_status_lists_there_renames_with_both_names() {
    let listed =
        " M build/a.js\0R  build/new.js\0build/old.js\0?? build/deep/n.js\0 M buildx/no.js\0x\0";
    let git = Arc::new(ScriptedGit::new().answers(&status("build"), listed));
    assert_eq!(
        vcs(&git)
            .changes_under(&["build".into(), "build".into()], None)
            .unwrap(),
        [
            "build/a.js",
            "build/new.js",
            "build/old.js",
            "build/deep/n.js"
        ]
    );
    let quiet = Arc::new(ScriptedGit::new().answers(&status("dist"), ""));
    assert_eq!(
        vcs(&quiet)
            .changes_under(&["dist".into()], None)
            .unwrap_err()
            .to_string(),
        "--dir dist: nothing changed under it"
    );
}

#[test]
fn the_task_folder_the_root_and_above_are_never_committed_whole() {
    let git = Arc::new(ScriptedGit::new());
    let vcs = vcs(&git);
    for (name, says) in [
        (".", "not the repository itself or above it"),
        ("..", "not the repository itself or above it"),
        (
            ".agentic-task-manager",
            "the task folder isn't committed this way",
        ),
        (
            ".agentic-task-manager/reviews",
            "the task folder isn't committed this way",
        ),
    ] {
        let refused = vcs
            .changes_under(&[name.to_string()], None)
            .unwrap_err()
            .to_string();
        assert!(refused.contains(says), "{name}: {refused}");
    }
    assert_eq!(git.asked_args(), Vec::<Vec<String>>::new());
}

#[test]
fn a_commit_adds_the_files_git_knows_commits_exactly_those_and_gives_its_sha() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&known("a.txt"), "a.txt\n")
            .answers(&[LITERAL, "add", "-A", "--", "a.txt"], "")
            .answers(
                &[
                    LITERAL, "commit", "-q", "-m", "Fix", "--", "a.txt", "gone.txt",
                ],
                "",
            )
            .answers(&["rev-parse", "HEAD"], &format!("{}\n", "abc1".repeat(10))),
    );
    assert_eq!(
        vcs(&git)
            .commit(
                &[
                    atm_common::ProjectPath::parse("a.txt").unwrap(),
                    atm_common::ProjectPath::parse("gone.txt").unwrap()
                ],
                "Fix"
            )
            .unwrap(),
        "abc1".repeat(10)
    );
    let asked = git.asked_args();
    assert!(
        !asked
            .iter()
            .any(|a| a.contains(&"add".to_string()) && a.contains(&"gone.txt".to_string())),
        "{asked:?}"
    );
}

#[test]
fn a_commit_git_refuses_says_why() {
    let git = Arc::new(ScriptedGit::new().fails(
        &[LITERAL, "commit", "-q", "-m", "Fix", "--", "gone.txt"],
        1,
        "pre-commit hook: no\n",
    ));
    assert_eq!(
        vcs(&git)
            .commit(
                &[atm_common::ProjectPath::parse("gone.txt").unwrap()],
                "Fix"
            )
            .unwrap_err()
            .to_string(),
        "git commit failed: pre-commit hook: no"
    );
}
