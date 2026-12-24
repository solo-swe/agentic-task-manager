//! The branch read from a git folder's `HEAD` in a test's own folder, without running git: a branch, a detached head,
//! another reference, none, and a linked worktree's; and a clone's worktrees read from its git folder: none outside
//! git, the main one first, then the linked ones by name, those gone left out.

use std::path::Path;
use std::sync::Arc;

use atm_common::BranchName;

use super::scripted::ScriptedGit;
use super::{Git, GitAnswer, Worktree, checked_out_branch, head_branch, worktrees};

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

/// A git atm stopped failed, with no output and a message naming its command and the limit it ran past (ATM-1259)
#[test]
fn a_git_stopped_after_its_time_limit_failed_and_says_which_command_it_was() {
    let answer = GitAnswer::stopped(
        &["patch-id", "--stable"],
        std::time::Duration::from_secs(600),
    );
    assert!(!answer.success());
    assert_eq!(answer.code, None);
    assert_eq!(answer.stdout, b"");
    assert_eq!(
        String::from_utf8(answer.stderr).unwrap(),
        "git patch-id --stable didn't answer in 600 s, so atm stopped it"
    );
    assert!(
        super::GIT_TIME_LIMIT >= std::time::Duration::from_secs(60),
        "far longer than any command takes"
    );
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

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn outside_git_or_in_a_bare_repository_or_a_linked_worktree_there_are_no_worktrees() {
    let dir = atm_common::test_dir::TestDir::new();
    assert_eq!(worktrees(dir.path()), []);
    write(&dir.path().join("HEAD"), "ref: refs/heads/main\n");
    assert_eq!(worktrees(dir.path()), []);
    // A `.git` file (the root is itself a linked worktree) isn't a main worktree
    write(&dir.path().join(".git"), "gitdir: elsewhere\n");
    assert_eq!(worktrees(dir.path()), []);
}

#[test]
fn the_main_worktree_comes_first_then_the_linked_ones_by_name_without_those_gone() {
    let dir = atm_common::test_dir::TestDir::new();
    let root = dir.path().join("repo");
    let git = root.join(".git");
    write(&git.join("HEAD"), "ref: refs/heads/main\n");
    let linked = |name: &str, gitdir: &str, head: &str| {
        let admin = git.join("worktrees").join(name);
        write(&admin.join("gitdir"), gitdir);
        write(&admin.join("HEAD"), head);
    };
    let (b, a) = (dir.path().join("b"), dir.path().join("a"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    linked(
        "b",
        &format!("{}\n", b.join(".git").display()),
        "ref: refs/heads/feature-b\n",
    );
    // Spaces around it are git's, not the folder's; a detached HEAD is on its short SHA
    linked(
        "a",
        &format!("  {}  \n", a.join(".git").display()),
        "0123456789abcdef\n",
    );
    linked(
        "gone",
        &format!("{}\n", dir.path().join("gone/.git").display()),
        "ref: refs/heads/x\n",
    );
    linked("empty", "", "ref: refs/heads/y\n");
    std::fs::create_dir_all(git.join("worktrees/no-gitdir")).unwrap();
    let branch = |b: &str| Some(BranchName::parse(b).unwrap());
    assert_eq!(
        worktrees(&root),
        [
            Worktree {
                folder: root.clone(),
                branch: branch("main"),
                main: true
            },
            Worktree {
                folder: a,
                branch: branch("0123456"),
                main: false
            },
            Worktree {
                folder: b,
                branch: branch("feature-b"),
                main: false
            },
        ]
    );
}

#[test]
fn a_main_worktree_without_linked_ones_or_a_head_is_listed_alone_with_no_branch() {
    let dir = atm_common::test_dir::TestDir::new();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    assert_eq!(
        worktrees(dir.path()),
        [Worktree {
            folder: dir.path().to_path_buf(),
            branch: None,
            main: true
        }]
    );
}
