//! A task's approval on a mock repository: current or stale by each kind of round, a later review taking an earlier
//! approval's place, and what applying it does to the task from each status.

use std::sync::{Arc, Mutex};

use atm_vcs::{Diff, MockVersionControl, Vcs};
use serde_json::{Value, json};

use super::super::test_support::{
    AGENT, HAKAN, as_actor, at_commit, new_review, notes, project_on, round, stored, task, tasks,
    tid,
};
use super::{TaskApproval, apply_approval, approval_of};
use crate::changes::change_task_status;
use crate::project::Project;
use crate::reviews::{
    CodeVersion, Increment, ReviewRef, Status, Verdict, baseline_at, create, submit,
};
use crate::state::StatusCommand;
use atm_common::{Error, ObjectId};

/// `sha` as an object ID
fn id(sha: &str) -> ObjectId {
    ObjectId::parse(sha).unwrap()
}

const BASE: &str = "1111111111111111111111111111111111111111";
const HEAD: &str = "2222222222222222222222222222222222222222";
const INSIDE: &str = "3333333333333333333333333333333333333333";
const LATER: &str = "4444444444444444444444444444444444444444";
/// The change every first round holds, and the working copy's diff to begin with: `plan.md` added
const ONE: &str = "diff --git a/plan.md b/plan.md\nnew file mode 100644\n--- /dev/null\n+++ b/plan.md\n@@ -0,0 +1 @@\n+one\n";

/// A repository whose working copy and files diff as `now` holds, and whose `BASE..HEAD` holds `INSIDE` and `HEAD`
fn repository(now: &Arc<Mutex<String>>) -> Vcs {
    let mut git = MockVersionControl::new();
    git.expect_in_repository().return_const(true);
    git.expect_shown_folder().return_const(None);
    git.expect_user().return_const(None);
    git.expect_resolve()
        .returning(|rev| ObjectId::parse(rev.as_str()).ok());
    // A commit round's commit kept as the review opens (ADR-018 §7)
    git.expect_keep().returning(|_, commit| {
        ObjectId::parse(commit.as_str())
            .ok()
            .ok_or_else(|| Error::NotFound(commit.as_str().into()))
    });
    git.expect_commits_between().returning(|_, _| {
        Ok([INSIDE, HEAD]
            .iter()
            .map(|c| (ObjectId::parse(c).unwrap(), "feat(T-1): x".to_owned()))
            .collect())
    });
    // A commit round's files, derived as it is read (ADR-018 §7): none here, no cache
    git.expect_data_folder().return_const(None);
    git.expect_file_changes()
        .returning(|_, _, _| Ok(Vec::new()));
    git.expect_submodules_at().returning(|_| Ok(Vec::new()));
    let working = Arc::clone(now);
    git.expect_diff_working().returning(move |_, _| {
        Ok(Diff {
            patch: working.lock().unwrap().clone(),
            files: Vec::new(),
        })
    });
    let files = Arc::clone(now);
    git.expect_diff_files().returning(move |_| {
        Ok(Diff {
            patch: files.lock().unwrap().clone(),
            files: Vec::new(),
        })
    });
    Vcs::new(Arc::new(git))
}

/// The code at the commit `sha`
fn commit(sha: &str) -> Box<dyn CodeVersion> {
    at_commit(&ObjectId::parse(sha).unwrap())
}

/// A round of `version`, by the agent
fn first(version: Box<dyn CodeVersion>) -> Increment {
    Increment {
        version,
        ..round(AGENT)
    }
}

/// The round a range `BASE..HEAD` makes: at `HEAD`
fn range() -> Box<dyn CodeVersion> {
    commit(HEAD)
}

/// T-1 in progress, its recorded commit `commit`; CR-1, its review by the agent from `BASE`, its first round `version`,
/// approved by Hakan; worked on by `actor`. The working copy's diff, to change
fn approved(
    version: Box<dyn CodeVersion>,
    commit_of_task: Option<&str>,
    actor: &str,
) -> (Project, Arc<Mutex<String>>) {
    approved_from(commit(BASE), version, commit_of_task, actor)
}

/// [`approved`], of a review whose work starts at `baseline`.
fn approved_from(
    baseline: Box<dyn CodeVersion>,
    version: Box<dyn CodeVersion>,
    commit: Option<&str>,
    actor: &str,
) -> (Project, Arc<Mutex<String>>) {
    let now = Arc::new(Mutex::new(ONE.to_owned()));
    let mut t1 = json!({"id": "T-1", "name": "T-1", "type": "feature", "status": "in_progress", "started_by": AGENT});
    if let Some(sha) = commit {
        t1["commit"] = Value::from(sha);
    }
    let mut p = project_on(&tasks(&[t1]), AGENT, repository(&now));
    let opening = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    let opening = crate::reviews::new_code_review(opening.data, opening.covers, baseline);
    create(&mut p, opening, &first(version)).unwrap();
    let mut hakan = as_actor(p, HAKAN);
    submit(
        &mut hakan,
        &ReviewRef("CR-1".into()),
        Verdict::Approve,
        None,
        None,
    )
    .unwrap();
    (as_actor(hakan, actor), now)
}

fn reference(approval: Option<TaskApproval>) -> Option<(bool, String)> {
    approval.map(|a| match a {
        TaskApproval::Current(review) => (true, review.0),
        TaskApproval::Stale(review) => (false, review.0),
    })
}

#[test]
fn a_range_reviews_approval_is_current_while_the_tasks_commit_is_one_it_holds() {
    let current = Some((true, "CR-1".to_owned()));
    let stale = Some((false, "CR-1".to_owned()));
    for (commit, expected) in [
        (None, &current),
        (Some(HEAD), &current),
        (Some(INSIDE), &current),
        // A short SHA, as a person may have written it
        (Some(&INSIDE[..12]), &current),
        (Some(LATER), &stale),
    ] {
        let (p, _) = approved(range(), commit, AGENT);
        assert_eq!(
            &reference(approval_of(&p, &tid("T-1")).unwrap()),
            expected,
            "{commit:?}"
        );
    }
}

/// ATM-1071: a first commit round holds its commit and those from the review's baseline to it; a later one those from
/// where the round before ended
#[test]
fn a_commit_round_holds_its_commit_and_those_from_where_it_starts() {
    for (sha, current) in [(INSIDE, true), (HEAD, true), (LATER, false)] {
        let (p, _) = approved(commit(HEAD), Some(sha), AGENT);
        assert_eq!(
            reference(approval_of(&p, &tid("T-1")).unwrap()),
            Some((current, "CR-1".into())),
            "{sha}"
        );
    }
    // Round 2: from round 1's head, which the mock's range answers for
    let (p, now) = approved(range(), None, AGENT);
    let mut reviews = crate::reviews::store(&p).unwrap();
    let cr1 = ReviewRef("CR-1".into());
    atm_review::Reviews::new(&mut reviews)
        .add_round(&cr1, &first(commit(LATER)))
        .unwrap();
    let atm_review::code_review::ReviewModel::Code(review) = reviews.review(&cr1).unwrap() else {
        panic!("a code review")
    };
    let repo = repository(&now);
    assert!(super::reviewed(&repo, &review, LATER));
    assert!(super::reviewed(&repo, &review, INSIDE));
    assert!(!super::reviewed(
        &repo,
        &review,
        "5555555555555555555555555555555555555555"
    ));
}

/// A change stored on a commit (a working tree's round, or own commits from an atm before ADR-018, read back so) holds
/// no commit: its approval finishes no task, whatever the task's commit
#[test]
fn a_change_stored_on_a_commit_holds_no_commit() {
    for sha in [INSIDE, HEAD, LATER] {
        let (p, _) = approved(stored(Some(&id(BASE)), ONE), Some(sha), AGENT);
        assert_eq!(approval_of(&p, &tid("T-1")).unwrap(), None, "{sha}");
    }
}

#[test]
fn a_files_review_is_current_while_its_files_are_what_was_approved() {
    let (p, now) = approved_from(baseline_at(None), stored(None, ONE), Some(LATER), AGENT);
    assert_eq!(
        reference(approval_of(&p, &tid("T-1")).unwrap()),
        Some((true, "CR-1".into()))
    );
    *now.lock().unwrap() = "two".into();
    assert_eq!(
        reference(approval_of(&p, &tid("T-1")).unwrap()),
        Some((false, "CR-1".into()))
    );
}

/// ATM-1123: an approval whose last round is the working copy's (a live review's, from an atm before it) finishes no
/// task, the working copy as approved or not: done finds no approval and changes nothing
#[test]
fn an_approval_of_the_working_copy_counts_for_nothing() {
    for diff in [ONE, "two"] {
        let (mut p, now) = approved(stored(Some(&id(BASE)), ONE), None, AGENT);
        *now.lock().unwrap() = diff.into();
        assert_eq!(approval_of(&p, &tid("T-1")).unwrap(), None, "{diff}");
        let before = task(&p, "T-1");
        assert_eq!(apply_approval(&mut p, &tid("T-1")).unwrap(), None, "{diff}");
        assert_eq!(task(&p, "T-1"), before, "{diff}");
    }
}

/// A live review of the working copy, then a round of the range: the task's commit is looked for in the range's
/// commits, the working copy's round holding none
#[test]
fn a_reviews_round_of_the_working_copy_holds_no_commit() {
    for (commit, current) in [(INSIDE, true), (LATER, false)] {
        let (mut p, _) = approved(stored(Some(&id(BASE)), ONE), Some(commit), AGENT);
        p = as_actor(p, AGENT);
        crate::reviews::add_round(&mut p, &ReviewRef("CR-1".into()), &first(range())).unwrap();
        let mut hakan = as_actor(p, HAKAN);
        submit(
            &mut hakan,
            &ReviewRef("CR-1".into()),
            Verdict::Approve,
            None,
            None,
        )
        .unwrap();
        assert_eq!(
            reference(approval_of(&hakan, &tid("T-1")).unwrap()),
            Some((current, "CR-1".into())),
            "{commit}"
        );
    }
}

/// With no repository there is nothing to have moved on: an approval counts
#[test]
fn an_approval_in_a_project_with_no_repository_counts() {
    let mut p = super::super::test_support::project(
        &tasks(&[super::super::test_support::in_progress("T-1")]),
        AGENT,
    );
    create(
        &mut p,
        new_review(&["T-1"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let mut hakan = as_actor(p, HAKAN);
    submit(
        &mut hakan,
        &ReviewRef("CR-1".into()),
        Verdict::Approve,
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        reference(approval_of(&hakan, &tid("T-1")).unwrap()),
        Some((true, "CR-1".into()))
    );
}

#[test]
fn only_the_tasks_latest_review_counts_and_only_approved() {
    let (mut p, _) = approved(range(), None, AGENT);
    // A task no review names, and a later review of T-1 waiting: no approval
    assert_eq!(approval_of(&p, &tid("T-9")).unwrap(), None);
    let again = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    let again = crate::reviews::new_code_review(again.data, again.covers, commit(BASE));
    create(&mut p, again, &first(range())).unwrap();
    assert_eq!(approval_of(&p, &tid("T-1")).unwrap(), None);
}

#[test]
fn a_current_approval_moves_a_task_in_progress_or_a_persons_in_to_do_to_approved() {
    // In progress: in review and approved, the notes naming the review
    let (mut p, _) = approved(range(), None, AGENT);
    change_task_status(&mut p, &StatusCommand::Start, &tid("T-1"), None).unwrap();
    assert_eq!(task(&p, "T-1")["status"], "in_progress");
    let moved = apply_approval(&mut p, &tid("T-1")).unwrap().unwrap();
    assert_eq!(moved.0, "CR-1");
    assert_eq!(
        (
            task(&p, "T-1")["status"].clone(),
            task(&p, "T-1")["review_state"].clone()
        ),
        (json!("in_review"), json!("approved"))
    );
    assert!(
        notes(&p, "T-1")
            .iter()
            .any(|n| n.contains("approved in CR-1"))
    );
    // To do, by a person: the same; by an agent: left alone (it starts the task first)
    for (actor, moves) in [(HAKAN, true), (AGENT, false)] {
        let (p, _) = approved(range(), None, AGENT);
        let mut p = as_actor(p, AGENT);
        change_task_status(&mut p, &StatusCommand::Start, &tid("T-1"), None).unwrap();
        change_task_status(
            &mut p,
            &StatusCommand::Release { handoff: None },
            &tid("T-1"),
            None,
        )
        .unwrap();
        assert_eq!(task(&p, "T-1")["status"], "todo");
        let mut p = as_actor(p, actor);
        assert_eq!(
            apply_approval(&mut p, &tid("T-1")).unwrap().is_some(),
            moves,
            "{actor}"
        );
        assert_eq!(
            task(&p, "T-1")["status"],
            if moves { "in_review" } else { "todo" },
            "{actor}"
        );
    }
}

#[test]
fn applying_leaves_a_task_already_approved_or_with_no_current_approval_as_it_is() {
    let (mut p, _) = approved(range(), None, AGENT);
    assert_eq!(apply_approval(&mut p, &tid("T-1")).unwrap(), None);
    assert_eq!(task(&p, "T-1")["review_state"], "approved");
    // A task the project hasn't: nothing to apply
    assert_eq!(apply_approval(&mut p, &tid("T-9")).unwrap(), None);
    // Stale, in progress: nothing moves; done is then refused by the review mode, as without a review
    let (mut p, _) = approved(range(), Some(LATER), AGENT);
    change_task_status(&mut p, &StatusCommand::Start, &tid("T-1"), None).unwrap();
    assert_eq!(apply_approval(&mut p, &tid("T-1")).unwrap(), None);
    assert_eq!(task(&p, "T-1")["status"], "in_progress");
}

#[test]
fn a_stale_approval_on_a_task_approved_in_review_refuses_its_agent_not_a_person() {
    let (mut agent, _) = approved(range(), Some(LATER), AGENT);
    let refused = apply_approval(&mut agent, &tid("T-1")).unwrap_err();
    assert!(matches!(refused, Error::Refused(_)));
    assert_eq!(
        refused.to_string(),
        "T-1's approval in CR-1 is stale: a commit landed on it since. Add a round (atm review round CR-1 …)"
    );
    let mut person = as_actor(agent, HAKAN);
    assert_eq!(apply_approval(&mut person, &tid("T-1")).unwrap(), None);
}
