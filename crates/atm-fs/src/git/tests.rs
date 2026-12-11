//! The branch read from a git folder's `HEAD` in a test's own folder, without running git: a branch, a detached head,
//! another reference, none, and a linked worktree's.

use std::path::Path;
use std::sync::Arc;

use atm_common::BranchName;

use super::scripted::ScriptedGit;
use super::{Git, GitAnswer, checked_out_branch, head_branch};

/// A question's answer is git's output trimmed, none when it fails or can't be started; a run gives git's whole
/// answer, with the folder, environment and input it was given
#[test]
fn a_question_is_answered_with_gits_output_trimmed_and_none_when_it_fails() {
    let script = Arc::new(ScriptedGit::new().answers(&["log"], " kept \n").fails(
        &["merge"],
        1,
        "conflict",
    ));
    let git = Git::of(Arc::clone(&script) as Arc<dyn super::GitCommands>);
    let here = Path::new("/repo");
    assert_eq!(git.ask(&["log"], here).as_deref(), Some("kept"));
    assert_eq!(git.ask(&["merge"], here), None);
    assert_eq!(
        git.ask(&["status"], here),
        None,
        "not scripted: can't start"
    );
    let answer = git
        .run(&["log"], here, &[("GIT_INDEX_FILE", here)], Some(b"in"))
        .unwrap();
    assert_eq!(answer.stdout, b" kept \n");
    let asked = script.asked().pop().unwrap();
    assert_eq!(
        (asked.cwd.as_path(), asked.env, asked.input),
        (
            here,
            vec!["GIT_INDEX_FILE".to_owned()],
            Some(b"in".to_vec())
        )
    );
    assert!(!GitAnswer::default().success(), "no exit code: a signal");
}

/// A folder's place in git is asked once and remembered, per query and folder, and shared by clones; another git
/// remembers its own
#[test]
fn a_folders_place_in_git_is_asked_once_and_remembered_per_git() {
    let script = Arc::new(
        ScriptedGit::new()
            .answers(&["rev-parse", "--show-toplevel"], "/repo\n")
            .fails(
                &["rev-parse", "--git-common-dir"],
                128,
                "not a git repository",
            ),
    );
    let git = Git::of(Arc::clone(&script) as Arc<dyn super::GitCommands>);
    let (repo, other) = (Path::new("/repo/src"), Path::new("/elsewhere"));
    for _ in 0..3 {
        assert_eq!(
            git.where_in("--show-toplevel", repo).as_deref(),
            Some("/repo")
        );
        assert_eq!(git.clone().where_in("--git-common-dir", repo), None);
    }
    assert_eq!(script.asked_args().len(), 2, "each asked once");
    let _ = git.where_in("--show-toplevel", other);
    assert_eq!(script.asked_args().len(), 3, "another folder is asked");
    let _ = Git::of(Arc::clone(&script) as Arc<dyn super::GitCommands>)
        .where_in("--show-toplevel", repo);
    assert_eq!(script.asked_args().len(), 4, "another git asks again");
}

#[test]
fn the_branch_is_read_from_head() {
    let dir = atm_common::test_dir::TestDir::new();
    let dot_git = dir.path().join(".git");
    std::fs::create_dir(&dot_git).unwrap();
    std::fs::write(dot_git.join("HEAD"), "ref: refs/heads/dev/1.0\n").unwrap();
    assert_eq!(
        checked_out_branch(dir.path())
            .as_ref()
            .map(BranchName::as_str),
        Some("dev/1.0")
    );
    std::fs::write(dot_git.join("HEAD"), "0123456789abcdef\n").unwrap();
    assert_eq!(
        checked_out_branch(dir.path())
            .as_ref()
            .map(BranchName::as_str),
        Some("0123456")
    );
    assert_eq!(checked_out_branch(&dir.path().join("none")), None);
}

#[test]
fn a_head_outside_refs_heads_is_its_whole_reference_and_an_empty_one_is_none() {
    let dir = atm_common::test_dir::TestDir::new();
    for (head, branch) in [
        (
            "ref: refs/remotes/origin/main\n",
            Some("refs/remotes/origin/main"),
        ),
        ("  ref: refs/heads/main  \r\n", Some("main")),
        // A reference no branch can be named: none
        ("ref: refs/heads/a..b\n", None),
        ("ref: refs/heads/\n", None),
        ("\n", None),
        ("", None),
    ] {
        std::fs::write(dir.path().join("HEAD"), head).unwrap();
        assert_eq!(
            head_branch(dir.path()).as_ref().map(BranchName::as_str),
            branch,
            "{head:?}"
        );
    }
}

#[test]
fn a_linked_worktrees_branch_is_read_from_the_git_folder_its_dot_git_file_names() {
    let dir = atm_common::test_dir::TestDir::new();
    let admin = dir.path().join("repo/.git/worktrees/wt");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::write(admin.join("HEAD"), "ref: refs/heads/feature\n").unwrap();
    let worktree = dir.path().join("wt");
    std::fs::create_dir(&worktree).unwrap();
    // Relative to the worktree, as `git worktree add --relative-paths` writes it, or absolute
    for line in [
        "gitdir: ../repo/.git/worktrees/wt\n".to_string(),
        format!("gitdir: {}\n", admin.display()),
    ] {
        std::fs::write(worktree.join(".git"), &line).unwrap();
        assert_eq!(
            checked_out_branch(&worktree)
                .as_ref()
                .map(BranchName::as_str),
            Some("feature"),
            "{line}"
        );
    }
    // A `.git` file that names no git folder: none
    std::fs::write(worktree.join(".git"), "not a gitdir line\n").unwrap();
    assert_eq!(checked_out_branch(&worktree), None);
}
