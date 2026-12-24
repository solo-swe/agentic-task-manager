//! git run for real: its answers, a failing command, what it reads on stdin and the environment it runs in, and where
//! a folder is in git.

use std::path::Path;

use super::Git;

#[test]
fn where_in_git_answers_as_git_does_and_none_outside_it() {
    let git = Git::system();
    let dir = atm_common::test_dir::TestDir::new();
    assert_eq!(git.where_in("--git-common-dir", dir.path()), None);
    let repo = dir.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    assert!(git.ask(&["init", "-q"], &repo).is_some());
    assert_eq!(
        git.where_in("--git-common-dir", &repo),
        git.ask(&["rev-parse", "--git-common-dir"], &repo)
    );
}

#[test]
fn a_failing_git_command_is_none_and_one_that_works_its_output() {
    let git = Git::system();
    assert_eq!(git.ask(&["no-such-command"], &std::env::temp_dir()), None);
    assert!(
        git.ask(&["--version"], &std::env::temp_dir())
            .is_some_and(|v| v.starts_with("git version"))
    );
}

#[test]
fn git_reads_what_it_is_fed_in_the_environment_it_is_given() {
    let dir = atm_common::test_dir::TestDir::new();
    let git = Git::system();
    assert!(git.ask(&["init", "-q"], dir.path()).is_some());
    let index = dir.path().join("other-index");
    let answer = git
        .run(
            &["hash-object", "--stdin"],
            dir.path(),
            &[("GIT_INDEX_FILE", Path::new(&index))],
            Some(b"text\n"),
        )
        .unwrap();
    assert!(answer.success());
    assert_eq!(answer.stdout.len(), 41, "an object ID and a newline");
}

/// A git that writes as it reads, fed more than its output pipe holds, answers in full: written all first, its output
/// filled the pipe and both waited for good (ATM-1259, `patch-id` over a long range)
#[test]
fn a_git_that_writes_as_it_reads_answers_a_large_input_in_full() {
    use std::fmt::Write as _;
    let commits = 4000;
    let mut patches = String::new();
    for n in 0..commits {
        write!(
            patches,
            "commit {n:040x}\n\ndiff --git a/f{n} b/f{n}\n--- a/f{n}\n+++ b/f{n}\n@@ -1 +1 @@\n-old {n}\n+new {n}\n"
        )
        .unwrap();
    }
    let answer = Git::system()
        .run(
            &["patch-id", "--stable"],
            &std::env::temp_dir(),
            &[],
            Some(patches.as_bytes()),
        )
        .unwrap();
    assert!(answer.success(), "{answer:?}");
    assert!(answer.stdout.len() > 64 * 1024, "more than a pipe holds");
    assert_eq!(
        String::from_utf8(answer.stdout).unwrap().lines().count(),
        commits
    );
}

/// A git still running after its time limit is stopped, and answers as stopped, naming its command; one that ends
/// in time answers as it did
#[test]
fn a_git_still_running_after_its_limit_is_stopped_and_answers_so() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let started = || {
        // Its stdin open and never written to: it waits for good
        Command::new("git")
            .args(["hash-object", "--stdin"])
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let args = ["hash-object", "--stdin"];
    let since = Instant::now();
    let answer = super::child::answer(started(), &args, None, Duration::from_millis(200)).unwrap();
    assert!(since.elapsed() < Duration::from_secs(30));
    assert_eq!(
        answer,
        super::GitAnswer::stopped(&args, Duration::from_millis(200))
    );
    let answer =
        super::child::answer(started(), &args, Some(b"x"), Duration::from_secs(60)).unwrap();
    assert!(answer.success());
}
