//! The remote asked of a scripted git: the base branch, a file on the remote branch, the origin's address.

use std::sync::Arc;

use crate::git::test_support::vcs;
use atm_fs::git::scripted::ScriptedGit;

#[test]
fn the_base_is_the_remotes_default_branch_else_main() {
    let args = ["symbolic-ref", "--short", "refs/remotes/origin/HEAD"];
    let git = Arc::new(ScriptedGit::new().answers(&args, "origin/develop\n"));
    assert_eq!(vcs(&git).default_base(), "develop");
    let odd = Arc::new(ScriptedGit::new().answers(&args, "develop\n"));
    assert_eq!(vcs(&odd).default_base(), "main", "no remote in the answer");
    let none = Arc::new(ScriptedGit::new());
    assert_eq!(vcs(&none).default_base(), "main");
}

#[test]
fn a_file_on_the_remote_branch_is_read_as_it_is_there_and_odd_names_never_asked() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&["show", "origin/main:tasks.json"], "{\"tasks\": []}\n")
            .fails(
                &["show", "origin/main:gone.json"],
                128,
                "fatal: path does not exist",
            ),
    );
    let vcs = vcs(&git);
    assert_eq!(
        vcs.file_on_remote_branch(
            &atm_common::BranchName::parse("main").unwrap(),
            "tasks.json"
        )
        .as_deref(),
        Some("{\"tasks\": []}\n")
    );
    assert_eq!(
        vcs.file_on_remote_branch(&atm_common::BranchName::parse("main").unwrap(), "gone.json"),
        None
    );
    assert_eq!(
        vcs.file_on_remote_branch(
            &atm_common::BranchName::parse("main").unwrap(),
            "unscripted.json"
        ),
        None,
        "git couldn't answer"
    );
    // A branch atm's rule doesn't take (one git could misread, "--all", is no branch's name), or a path that is an
    // option: never asked
    let asked = git.asked_args().len();
    let branch = |name| atm_common::BranchName::parse(name).unwrap();
    assert_eq!(
        vcs.file_on_remote_branch(&branch("a#b"), "tasks.json"),
        None
    );
    assert_eq!(vcs.file_on_remote_branch(&branch("main"), "-p"), None);
    assert_eq!(git.asked_args().len(), asked);
}

#[test]
fn the_origins_address_is_gits() {
    let git = Arc::new(
        ScriptedGit::new().answers(&["remote", "get-url", "origin"], "git@github.com:a/b.git\n"),
    );
    assert_eq!(
        vcs(&git).remote_url().as_deref(),
        Some("git@github.com:a/b.git")
    );
    assert_eq!(vcs(&Arc::new(ScriptedGit::new())).remote_url(), None);
}

/// A fetch of one branch into its remote-tracking branch: git's failure is the error; a branch atm's rule refuses is
/// never asked
#[test]
fn a_branch_is_fetched_alone_into_its_remote_tracking_branch() {
    let start = ["fetch", "--quiet", "--no-tags", "origin"];
    let shared = "+refs/heads/team/s1:refs/remotes/origin/team/s1";
    let gone = "+refs/heads/gone:refs/remotes/origin/gone";
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&[&start[..], &[shared]].concat(), "")
            .fails(
                &[&start[..], &[gone]].concat(),
                128,
                "fatal: couldn't find remote ref gone",
            ),
    );
    let vcs = vcs(&git);
    let branch = |name| atm_common::BranchName::parse(name).unwrap();
    vcs.fetch_branch(&branch("team/s1")).unwrap();
    let refused = vcs.fetch_branch(&branch("gone")).unwrap_err().to_string();
    assert!(
        refused.contains("couldn't find remote ref gone"),
        "{refused}"
    );
    let asked = git.asked_args().len();
    assert!(vcs.fetch_branch(&branch("a#b")).is_err());
    assert_eq!(git.asked_args().len(), asked);
}

/// The working copy's user: its name with its email, the name alone, none without a name (or an empty one); none
/// outside a repository, whatever git's own settings say
#[test]
fn the_user_is_gits_name_and_email_in_a_repository() {
    let name = ["config", "user.name"];
    let email = ["config", "user.email"];
    let repository = || ScriptedGit::new().answers(&["rev-parse", "--git-dir"], ".git\n");
    let both = repository()
        .answers(&name, "Ana Lima\n")
        .answers(&email, "ana@example.com\n");
    let user = vcs(&Arc::new(both)).user().unwrap();
    assert_eq!(user.to_string(), "Ana Lima <ana@example.com>");
    let no_email = repository().answers(&name, "Ana Lima\n");
    assert_eq!(vcs(&Arc::new(no_email)).user().unwrap().email(), None);
    let no_name = repository().answers(&email, "ana@example.com\n");
    assert_eq!(vcs(&Arc::new(no_name)).user(), None);
    let empty = repository().answers(&name, "\n");
    assert_eq!(vcs(&Arc::new(empty)).user(), None);
    let outside = ScriptedGit::new()
        .answers(&name, "Ana Lima\n")
        .answers(&email, "ana@example.com\n");
    assert_eq!(vcs(&Arc::new(outside)).user(), None);
}
