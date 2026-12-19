//! Live reviews on a mock working copy whose diff a test changes: the working copy as the round after the stored ones,
//! a checkpoint only when it changed, and no approval (ATM-1123).

use std::sync::{Arc, Mutex};

use atm_vcs::{Diff, MockVersionControl, Vcs};

use super::super::test_support::{
    HAKAN, in_progress, new_review, project, project_on, review, task, tasks,
};
use super::{checkpoint_now, subscribe_working_copy, working_now};
use crate::project::Project;
use crate::reviews::{Actor, Patch, ReviewRef, RoundKind, Status, Verdict, create, submit};
const BASE: &str = "1111111111111111111111111111111111111111";

/// A working copy whose diff against any base is what `diff` holds
fn working_copy(diff: &Arc<Mutex<String>>) -> Vcs {
    let mut git = MockVersionControl::new();
    git.expect_in_repository().return_const(true);
    git.expect_shown_folder().return_const(None);
    git.expect_resolve()
        .returning(|rev| atm_common::ObjectId::parse(rev.as_str()).ok());
    let diff = Arc::clone(diff);
    git.expect_diff_working().returning(move |_, _| {
        Ok(Diff {
            patch: diff.lock().unwrap().clone(),
            files: Vec::new(),
        })
    });
    Vcs::new(Arc::new(git))
}

/// T-1, the agent's in progress; CR-1, Hakan's live review of it, its first round the working copy at "one"
fn live() -> (Project, Arc<Mutex<String>>) {
    let diff = Arc::new(Mutex::new("one".to_owned()));
    let mut p = project_on(&tasks(&[in_progress("T-1")]), HAKAN, working_copy(&diff));
    let mut opening = new_review(&["T-1"], Status::Live, Some(HAKAN));
    opening.first.kind = RoundKind::Working { base: BASE.into() };
    opening.first.patch = Patch("one".into());
    create(&mut p, opening).unwrap();
    (p, diff)
}

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

#[test]
fn the_working_copy_is_a_round_only_when_it_changed_since_the_last_checkpoint() {
    let (p, diff) = live();
    assert_eq!(working_now(&p, &review(&p, "CR-1")).unwrap(), None);
    *diff.lock().unwrap() = "two".into();
    let now = working_now(&p, &review(&p, "CR-1")).unwrap().unwrap();
    assert_eq!(
        (now.kind, now.patch),
        (
            RoundKind::Working { base: BASE.into() },
            Patch("two".into())
        )
    );
    assert_eq!(now.by, Actor::from(HAKAN));
}

#[test]
fn a_review_that_isnt_live_or_whose_last_round_isnt_the_working_copys_has_none() {
    let (p, _) = live();
    let mut decided = review(&p, "CR-1");
    decided.header.status = Status::Approved;
    assert_eq!(working_now(&p, &decided).unwrap(), None);
    let mut ranged = review(&p, "CR-1");
    ranged.rounds[0].kind = RoundKind::Files;
    assert_eq!(working_now(&p, &ranged).unwrap(), None);
    let mut empty = review(&p, "CR-1");
    empty.rounds.clear();
    assert_eq!(working_now(&p, &empty).unwrap(), None);
}

#[test]
fn a_checkpoint_is_made_only_of_a_working_copy_that_changed() {
    let (p, diff) = live();
    assert_eq!(checkpoint_now(&p, &cr1()).unwrap(), 1);
    assert_eq!(review(&p, "CR-1").rounds.len(), 1);
    *diff.lock().unwrap() = "two".into();
    assert_eq!(checkpoint_now(&p, &cr1()).unwrap(), 2);
    assert_eq!(review(&p, "CR-1").rounds.len(), 2);
}

/// ATM-1123: a live review is commented on and closed, never approved; the refusal writes nothing, no checkpoint
/// either, and its task stays in progress
#[test]
fn a_live_review_is_never_approved_and_its_refusal_writes_nothing() {
    let (mut p, diff) = live();
    *diff.lock().unwrap() = "two".into();
    let refused = submit(&mut p, &cr1(), Verdict::Approve, None, None).unwrap_err();
    assert!(refused.to_string().contains("never approved"), "{refused}");
    let after = review(&p, "CR-1");
    assert_eq!(
        (after.header.status, after.rounds.len(), after.chains.len()),
        (Status::Live, 1, 0)
    );
    assert_eq!(task(&p, "T-1")["status"].as_str(), Some("in_progress"));
}

/// What a change in the working copy's folder a review could show: a path under it, not in `.git/` or atm's folder
#[test]
fn a_change_a_review_could_show_is_under_the_copy_outside_git_and_atms_folder() {
    use std::path::{Path, PathBuf};
    let root = Path::new("/w");
    let paths: Vec<PathBuf> = [
        "/w/src/a.rs",
        "/w/.git/index",
        "/w/.agentic-task-manager/tasks.json",
        "/elsewhere/b.rs",
        "/w",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    let shown: Vec<String> = super::reviewable(root, &paths)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(shown, ["src/a.rs"]);
    // A burst is shown when git ignores none of what a review could show of it
    for (ignored, shows) in [(false, true), (true, false)] {
        let mut git = MockVersionControl::new();
        git.expect_any_not_ignored().returning(move |files| {
            assert_eq!(
                files.iter().map(ToString::to_string).collect::<Vec<_>>(),
                ["src/a.rs"]
            );
            !ignored
        });
        assert_eq!(
            super::shows_change(&Vcs::new(Arc::new(git)), root, &paths),
            shows
        );
    }
}

#[test]
fn the_working_copy_is_watched_only_in_git_and_in_a_folder() {
    let (p, _) = live();
    let refused = subscribe_working_copy(&p, Arc::new(|| {})).err().unwrap();
    assert_eq!(refused.to_string(), "this project has no folder to watch");
    let outside = project(&tasks(&[]), HAKAN);
    let refused = subscribe_working_copy(&outside, Arc::new(|| {}))
        .err()
        .unwrap();
    assert_eq!(
        refused.to_string(),
        "reviews are of changes in git: this project isn't in a git repository"
    );
}
