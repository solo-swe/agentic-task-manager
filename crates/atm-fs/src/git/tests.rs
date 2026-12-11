//! The branch read from a git folder's `HEAD` in a test's own folder, without running git: a branch, a detached head,
//! another reference, none, and a linked worktree's.

use atm_common::BranchName;

use super::{checked_out_branch, head_branch};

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
