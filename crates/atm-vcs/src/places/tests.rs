//! Where commits are, asked of a scripted git: the three name-rev runs, their answers read, a commit git doesn't have
//! left out.

use std::sync::Arc;

use atm_common::{BranchName, CommitSha};
use atm_fs::git::scripted::ScriptedGit;

use super::{CommitPlace, ref_of};
use crate::git::test_support::vcs;

const ONE: &str = "1111111111111111111111111111111111111111";
const TWO: &str = "2222222222222222222222222222222222222222";
const GONE: &str = "3333333333333333333333333333333333333333";

fn sha(s: &str) -> CommitSha {
    CommitSha::parse(s).unwrap()
}

fn main() -> BranchName {
    BranchName::main()
}

#[test]
fn a_name_rev_answer_is_read_as_its_ref() {
    for (answer, name) in [
        ("main~1", Some("main")),
        ("feature/x", Some("feature/x")),
        ("tags/v0.47.0^0", Some("v0.47.0")),
        ("v0.52.0~3^2~1", Some("v0.52.0")),
        ("heads/main~2", Some("main")),
        ("remotes/origin/main", Some("origin/main")),
        ("undefined", None),
        ("~1", None),
    ] {
        assert_eq!(ref_of(answer), name, "{answer}");
    }
}

#[test]
fn each_commit_gets_its_branch_whether_the_base_holds_it_and_its_first_tag() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &["name-rev", "--refs=refs/heads/*", ONE, TWO, GONE],
                &format!("{ONE} main~4\n{TWO} atm-on-sidedb~1\n"),
            )
            .answers(
                &[
                    "name-rev",
                    "--refs=refs/heads/main",
                    "--refs=refs/remotes/origin/main",
                    ONE,
                    TWO,
                    GONE,
                ],
                &format!("{ONE} remotes/origin/main~6\n{TWO} undefined\n"),
            )
            .answers(
                &["name-rev", "--refs=refs/tags/*", ONE, TWO, GONE],
                &format!("{ONE} tags/v0.52.0~2\n{TWO} undefined\n"),
            ),
    );
    let places = vcs(&git)
        .commit_places(&[sha(ONE), sha(TWO), sha(GONE)], &main())
        .unwrap();
    assert_eq!(
        places[&sha(ONE)],
        CommitPlace {
            branch: Some(main()),
            in_base: true,
            release: Some(atm_common::TagName::parse("v0.52.0").unwrap()),
        }
    );
    assert_eq!(
        places[&sha(TWO)],
        CommitPlace {
            branch: Some(BranchName::parse("atm-on-sidedb").unwrap()),
            in_base: false,
            release: None,
        }
    );
    assert!(!places.contains_key(&sha(GONE)), "git doesn't have it");
}

#[test]
fn a_commit_no_branch_holds_is_still_placed() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &["name-rev", "--refs=refs/heads/*", ONE],
                &format!("{ONE} undefined\n"),
            )
            .answers(
                &[
                    "name-rev",
                    "--refs=refs/heads/main",
                    "--refs=refs/remotes/origin/main",
                    ONE,
                ],
                &format!("{ONE} undefined\n"),
            )
            .answers(
                &["name-rev", "--refs=refs/tags/*", ONE],
                &format!("{ONE} undefined\n"),
            ),
    );
    let places = vcs(&git).commit_places(&[sha(ONE)], &main()).unwrap();
    assert_eq!(places[&sha(ONE)], CommitPlace::default());
}

#[test]
fn no_commits_ask_git_nothing_and_a_failure_is_an_error() {
    let git = Arc::new(ScriptedGit::new());
    assert!(vcs(&git).commit_places(&[], &main()).unwrap().is_empty());
    assert_eq!(git.asked_args().len(), 0);
    let failing = Arc::new(ScriptedGit::new().fails(
        &["name-rev", "--refs=refs/heads/*", ONE],
        128,
        "fatal: not a git repository",
    ));
    assert!(vcs(&failing).commit_places(&[sha(ONE)], &main()).is_err());
}

#[test]
fn many_commits_are_asked_in_runs_short_enough_for_any_command_line() {
    let commits: Vec<CommitSha> = (0..450).map(|n| sha(&format!("{n:040x}"))).collect();
    let mut git = ScriptedGit::new();
    for set in [
        vec!["--refs=refs/heads/*"],
        vec!["--refs=refs/heads/main", "--refs=refs/remotes/origin/main"],
        vec!["--refs=refs/tags/*"],
    ] {
        for chunk in commits.chunks(super::COMMITS_PER_RUN) {
            let mut args = vec!["name-rev"];
            args.extend(set.iter().copied());
            args.extend(chunk.iter().map(CommitSha::as_str));
            let answer: String = chunk.iter().flat_map(|c| [c.as_str(), " main\n"]).collect();
            git = git.answers(&args, &answer);
        }
    }
    let git = Arc::new(git);
    let places = vcs(&git).commit_places(&commits, &main()).unwrap();
    assert_eq!(places.len(), 450);
    assert_eq!(git.asked_args().len(), 6, "two runs of each");
}
