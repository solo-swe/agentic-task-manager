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
