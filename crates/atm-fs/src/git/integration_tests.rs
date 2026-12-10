//! git run for real: its answers, a failing command, and where a folder is in git, remembered.

use super::{git, where_in_git};

#[test]
fn where_in_git_answers_as_git_does_and_none_outside_it() {
    let dir = atm_common::test_dir::TestDir::new();
    assert_eq!(where_in_git("--git-common-dir", dir.path()), None);
    let repo = dir.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    assert!(git(&["init", "-q"], &repo).is_some());
    let asked = where_in_git("--git-common-dir", &repo);
    assert_eq!(asked, git(&["rev-parse", "--git-common-dir"], &repo));
    // Asked again within the moment it is remembered: the same answer
    assert_eq!(where_in_git("--git-common-dir", &repo), asked);
}

#[test]
fn a_failing_git_command_is_none() {
    assert_eq!(git(&["no-such-command"], &std::env::temp_dir()), None);
}

#[test]
fn git_answers_with_its_output() {
    assert!(
        git(&["--version"], &std::env::temp_dir()).is_some_and(|v| v.starts_with("git version"))
    );
}
