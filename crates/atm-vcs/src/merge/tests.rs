//! Switching branches and merging them, asked of a scripted git: what is asked, and what each answer gives.

use std::sync::Arc;

use atm_fs::git::GitAnswer;
use atm_fs::git::scripted::ScriptedGit;

use super::*;
use crate::git::test_support::vcs;

const SHARED: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
const TASK: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";
const TREE: &str = "7777777777777777777777777777777777777777";
const MERGE: &str = "c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3";

fn branch(name: &str) -> BranchName {
    BranchName::parse(name).unwrap()
}

fn resolving(rev: &str) -> Vec<String> {
    ["rev-parse", "--verify", "--quiet", "--end-of-options"]
        .iter()
        .map(|&arg| arg.to_owned())
        .chain([format!("{rev}^{{commit}}")])
        .collect()
}

fn args(owned: &[String]) -> Vec<&str> {
    owned.iter().map(String::as_str).collect()
}

const OURS: &str = "refs/heads/dev/v4";
const THEIRS: &str = "refs/heads/atm/ATM-12";

/// Both branches there, the task's not in the shared one's history
fn tips() -> ScriptedGit {
    ScriptedGit::new()
        .answers(&args(&resolving(OURS)), &format!("{SHARED}\n"))
        .answers(&args(&resolving(THEIRS)), &format!("{TASK}\n"))
        .fails(
            &[
                "merge-base",
                "--is-ancestor",
                "--end-of-options",
                THEIRS,
                OURS,
            ],
            1,
            "",
        )
}

const TRIAL: [&str; 7] = [
    "merge-tree",
    "--write-tree",
    "--name-only",
    "--no-messages",
    "-z",
    OURS,
    THEIRS,
];

fn answer(code: i32, stdout: &str) -> GitAnswer {
    GitAnswer {
        code: Some(code),
        stdout: stdout.as_bytes().to_vec(),
        stderr: Vec::new(),
    }
}

#[test]
fn a_switch_makes_the_branch_from_the_full_ref_of_its_start_or_checks_out_one_made_before() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &[
                    "switch",
                    "--quiet",
                    "--no-guess",
                    "--create",
                    "atm/ATM-12",
                    "refs/heads/dev/v4",
                ],
                "",
            )
            .answers(&["switch", "--quiet", "--no-guess", "atm/ATM-7"], ""),
    );
    let copy = vcs(&git);
    copy.switch_branch(&branch("atm/ATM-12"), Some(&branch("dev/v4")))
        .unwrap();
    copy.switch_branch(&branch("atm/ATM-7"), None).unwrap();
    // Git's refusal is the error
    let refused = Arc::new(ScriptedGit::new().fails(
        &["switch", "--quiet", "--no-guess", "atm/ATM-7"],
        1,
        "error: Your local changes to the following files would be overwritten by checkout",
    ));
    let error = vcs(&refused)
        .switch_branch(&branch("atm/ATM-7"), None)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("git switch failed: error: Your local changes")
    );
}

#[test]
fn where_two_revisions_meet_is_gits_merge_base_or_none() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(
                &["merge-base", "--end-of-options", OURS, THEIRS],
                &format!("{SHARED}\n"),
            )
            .fails(&["merge-base", "--end-of-options", OURS, "orphan"], 1, ""),
    );
    let copy = vcs(&git);
    let (ours, theirs) = (Rev::new(OURS).unwrap(), Rev::new(THEIRS).unwrap());
    assert_eq!(copy.merge_base(&ours, &theirs).unwrap().as_str(), SHARED);
    assert_eq!(copy.merge_base(&ours, &Rev::new("orphan").unwrap()), None);
}

#[test]
fn a_trial_merge_is_contained_clean_with_its_tree_or_conflicted_in_its_files_each_named_once() {
    let into = branch("dev/v4");
    let from = branch("atm/ATM-12");
    // Contained: the task's tip is in the shared branch's history
    let contained = Arc::new(
        ScriptedGit::new()
            .answers(&args(&resolving(OURS)), &format!("{SHARED}\n"))
            .answers(&args(&resolving(THEIRS)), &format!("{TASK}\n"))
            .answers(
                &[
                    "merge-base",
                    "--is-ancestor",
                    "--end-of-options",
                    THEIRS,
                    OURS,
                ],
                "",
            ),
    );
    assert_eq!(
        vcs(&contained).merge_trial(&into, &from).unwrap(),
        MergeTrial::Contained
    );
    let clean = Arc::new(tips().answers_with(&TRIAL, answer(0, &format!("{TREE}\0"))));
    assert_eq!(
        vcs(&clean).merge_trial(&into, &from).unwrap(),
        MergeTrial::Clean {
            tree: ObjectId::parse(TREE).unwrap()
        }
    );
    let conflicted = Arc::new(tips().answers_with(
        &TRIAL,
        answer(1, &format!("{TREE}\0src/a.rs\0src/a.rs\0docs/b c.md\0\0")),
    ));
    assert_eq!(
        vcs(&conflicted).merge_trial(&into, &from).unwrap(),
        MergeTrial::Conflicted {
            paths: vec![
                ProjectPath::parse("src/a.rs").unwrap(),
                ProjectPath::parse("docs/b c.md").unwrap()
            ]
        }
    );
}

#[test]
fn a_trial_merge_refuses_a_branch_not_there_and_fails_on_gits_failure_or_an_answer_without_a_tree()
{
    let into = branch("dev/v4");
    let from = branch("atm/ATM-12");
    let missing = Arc::new(
        ScriptedGit::new()
            .answers(&args(&resolving(OURS)), &format!("{SHARED}\n"))
            .fails(&args(&resolving(THEIRS)), 1, ""),
    );
    assert!(matches!(
        vcs(&missing).merge_trial(&into, &from),
        Err(Error::NotFound(m)) if m == "atm/ATM-12 isn't a branch here"
    ));
    // An older git than 2.38 doesn't know `--write-tree`
    let old = Arc::new(tips().fails(&TRIAL, 129, "error: unknown option `write-tree'"));
    let error = vcs(&old).merge_trial(&into, &from).unwrap_err();
    assert_eq!(
        error.to_string(),
        "git merge-tree failed: error: unknown option `write-tree'"
    );
    let no_tree = Arc::new(tips().answers_with(&TRIAL, answer(0, "\0")));
    assert!(vcs(&no_tree).merge_trial(&into, &from).is_err());
    // Telling whether it is contained failed
    let unknown = Arc::new(
        ScriptedGit::new()
            .answers(&args(&resolving(OURS)), &format!("{SHARED}\n"))
            .answers(&args(&resolving(THEIRS)), &format!("{TASK}\n"))
            .fails(
                &[
                    "merge-base",
                    "--is-ancestor",
                    "--end-of-options",
                    THEIRS,
                    OURS,
                ],
                128,
                "fatal: bad object",
            ),
    );
    assert!(vcs(&unknown).merge_trial(&into, &from).is_err());
}

const COMMIT: [&str; 8] = [
    "commit-tree",
    TREE,
    "-p",
    SHARED,
    "-p",
    TASK,
    "-m",
    "Merge atm/ATM-12",
];

const MOVE: [&str; 6] = [
    "update-ref",
    "-m",
    "atm: merge atm/ATM-12",
    OURS,
    MERGE,
    SHARED,
];

#[test]
fn landing_a_merge_commits_its_tree_on_both_tips_and_moves_the_shared_branch_from_its_old_tip() {
    let into = branch("dev/v4");
    let from = branch("atm/ATM-12");
    let tree = ObjectId::parse(TREE).unwrap();
    let git = Arc::new(
        tips()
            .answers(&COMMIT, &format!("{MERGE}\n"))
            .answers(&MOVE, ""),
    );
    let merge = vcs(&git)
        .land_merge(&into, &from, &tree, "Merge atm/ATM-12")
        .unwrap();
    assert_eq!(merge.as_str(), MERGE);
}

#[test]
fn landing_a_merge_refuses_a_branch_not_there_and_a_shared_branch_moved_meanwhile() {
    let into = branch("dev/v4");
    let from = branch("atm/ATM-12");
    let tree = ObjectId::parse(TREE).unwrap();
    let missing = Arc::new(ScriptedGit::new().fails(&args(&resolving(OURS)), 1, ""));
    assert!(matches!(
        vcs(&missing).land_merge(&into, &from, &tree, "Merge atm/ATM-12"),
        Err(Error::NotFound(m)) if m == "dev/v4 isn't a branch here"
    ));
    let moved = Arc::new(tips().answers(&COMMIT, &format!("{MERGE}\n")).fails(
        &MOVE,
        128,
        "fatal: cannot lock ref: is at c4 but expected c1",
    ));
    assert!(matches!(
        vcs(&moved).land_merge(&into, &from, &tree, "Merge atm/ATM-12"),
        Err(Error::Conflict(m)) if m.starts_with("dev/v4 moved while atm/ATM-12 was merged")
    ));
    let refused = Arc::new(tips().fails(&COMMIT, 128, "fatal: not a valid tree"));
    assert!(
        vcs(&refused)
            .land_merge(&into, &from, &tree, "Merge atm/ATM-12")
            .is_err()
    );
}
