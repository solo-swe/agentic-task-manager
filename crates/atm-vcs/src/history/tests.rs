//! The history asked of a scripted git: what each question asks it, and what is made of its answer or its failure.

use std::sync::Arc;

use crate::Rev;
use crate::git::test_support::{ScriptedGit, vcs};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn rev(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

#[test]
fn a_revision_resolves_to_its_commit_or_tree_or_none() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "main^{commit}",
                ],
                &format!("{SHA}\n"),
            )
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "main^{tree}",
                ],
                "tree1\n",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.resolve(&rev("main")).as_deref(), Some(SHA));
    assert_eq!(vcs.resolve_tree(&rev("main")).as_deref(), Some("tree1"));
    assert_eq!(vcs.resolve(&rev("gone")), None, "git found no such commit");
}

#[test]
fn a_commit_is_in_the_history_when_git_says_it_is_an_ancestor() {
    let ask = |sha: &'static str| {
        vec![
            "merge-base",
            "--is-ancestor",
            "--end-of-options",
            sha,
            "HEAD",
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&ask("aaa"), "")
            .fails(&ask("bbb"), 1, ""),
    );
    let vcs = vcs(&git);
    assert!(vcs.in_history(&rev("aaa")));
    assert!(!vcs.in_history(&rev("bbb")));
    assert!(!vcs.in_history(&rev("ccc")), "git couldn't answer");
}

#[test]
fn a_message_is_read_stripped_and_a_failure_is_git_s_own_message() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &["log", "-1", "--format=%B", "--end-of-options", "aaa"],
                "Fix it\n\nWhy.\n\n",
            )
            .fails(
                &["log", "-1", "--format=%B", "--end-of-options", "bbb"],
                128,
                "fatal: bad object bbb\n",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.message(&rev("aaa")).unwrap(), "Fix it\n\nWhy.");
    assert_eq!(
        vcs.message(&rev("bbb")).unwrap_err().to_string(),
        "git log failed: fatal: bad object bbb"
    );
    assert_eq!(
        vcs.message(&rev("ccc")).unwrap_err().to_string(),
        "git isn't available"
    );
}

#[test]
fn the_commits_between_two_are_listed_oldest_first_with_their_messages() {
    let args = [
        "log",
        "--reverse",
        "--format=%H%x00%B%x00",
        "--end-of-options",
        "a..b",
    ];
    let git =
        Arc::new(ScriptedGit::new().answers(&args, "c1\0First\n\n\0\nc2\0Second\nmore\n\0\n"));
    assert_eq!(
        vcs(&git).commits_between(&rev("a"), &rev("b")).unwrap(),
        [
            ("c1".to_string(), "First".to_string()),
            ("c2".to_string(), "Second\nmore".to_string())
        ]
    );
    let none = Arc::new(ScriptedGit::new().answers(&args, ""));
    assert_eq!(
        vcs(&none).commits_between(&rev("a"), &rev("b")).unwrap(),
        Vec::new()
    );
    let failing = Arc::new(ScriptedGit::new().fails(&args, 128, "fatal: bad revision"));
    assert!(vcs(&failing).commits_between(&rev("a"), &rev("b")).is_err());
}

#[test]
fn the_first_commit_adding_a_file_is_the_oldest_and_an_option_is_never_asked() {
    let args = |file: &'static str| {
        vec![
            "--literal-pathspecs",
            "log",
            "--diff-filter=A",
            "--reverse",
            "--format=%H",
            "HEAD",
            "--",
            file,
        ]
    };
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&args("a.md"), "c1\nc2\n")
            .answers(&args("never.md"), ""),
    );
    let vcs = vcs(&git);
    assert_eq!(vcs.first_commit_adding("a.md").as_deref(), Some("c1"));
    assert_eq!(vcs.first_commit_adding("never.md"), None);
    assert_eq!(
        vcs.first_commit_adding("gone.md"),
        None,
        "git couldn't answer"
    );
    assert_eq!(vcs.first_commit_adding("--output=x"), None);
    assert!(
        !git.asked_args()
            .iter()
            .any(|a| a.contains(&"--output=x".to_string())),
        "never given to git"
    );
}

#[test]
fn head_is_the_commit_checked_out_and_none_outside_a_repository() {
    let outside = Arc::new(ScriptedGit::new().fails(
        &["rev-parse", "--git-dir"],
        128,
        "not a git repository",
    ));
    assert_eq!(vcs(&outside).head(), None);
    let inside = Arc::new(
        ScriptedGit::new()
            .answers(&["rev-parse", "--git-dir"], ".git\n")
            .answers(
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    "--end-of-options",
                    "HEAD^{commit}",
                ],
                SHA,
            ),
    );
    assert_eq!(vcs(&inside).head().as_deref(), Some(SHA));
}
