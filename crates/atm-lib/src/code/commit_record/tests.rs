//! Recording a commit that exists (ATM-918), on a mock repository and the in-memory store: which commits can be
//! recorded, and the hint when one's message names the task by none of its names.

use atm_common::Error;
use atm_vcs::fake::{FakeRepository, id};
use serde_json::json;

use super::super::test_support::{project, stored, tid};
use super::{RecordedCommit, mentions, record_commit};
use crate::project::Project;

/// A repository with one commit, named `name`, with `message`: on `HEAD`'s history, or on no branch
fn with_commit(name: &str, message: &str, on_head: bool) -> FakeRepository {
    let mut repository = FakeRepository::default();
    if on_head {
        repository.commit_on_head(name, message, &[]);
    } else {
        repository.commit_on_head("main", "the branch", &[]);
        repository.commit(name, &[]);
    }
    repository
}

/// The ID of the commit named `abc1234`, whole and as atm shortens it
fn sha() -> (String, String) {
    let sha = id("abc1234");
    let short = sha.as_str()[..7].to_owned();
    (sha.to_string(), short)
}

fn plain() -> Project {
    project(
        json!({}),
        json!([{"id": "T-1", "name": "Fix it", "type": "bugfix", "status": "in_progress"}]),
        json!([]),
        json!({}),
        "claude:me",
    )
}

/// The hint recording a commit with `message` gives
fn hint_for(p: &mut Project, task: &str, message: &str) -> Option<String> {
    let vcs = with_commit("abc1234", message, true);
    record_commit(p, Some(&vcs.handle()), &tid(task), "abc1234")
        .unwrap()
        .hint
}

const HINT: &str = "its message doesn't mention T-1: is it the task's commit?";

#[test]
fn a_task_id_is_mentioned_only_as_a_whole_word() {
    assert!(mentions("feat(T-1): x", "T-1"));
    assert!(mentions("T-1", "T-1"));
    assert!(mentions("see T-3 and T-1.", "T-1"));
    for inside in ["feat(T-12): x", "xT-1", "T-1_b", "AT-1", "T-1-2"] {
        assert!(!mentions(inside, "T-1"), "{inside}");
    }
}

#[test]
fn a_commit_on_the_branch_is_recorded_with_its_summary() {
    let mut p = plain();
    let (sha, short) = sha();
    let named = with_commit("abc1234", "fix(T-1): the fix\n\nbody", true);
    let recorded = record_commit(&mut p, Some(&named.handle()), &tid("T-1"), "abc1234").unwrap();
    // Served in this order, every field there, the hint null without one
    assert_eq!(
        json!(recorded).to_string(),
        json!({"task": "T-1", "commit": sha, "summary": "fix(T-1): the fix", "recorded": true, "hint": null})
            .to_string()
    );
    assert_eq!(
        recorded.lines(),
        [format!("T-1: recorded {short} fix(T-1): the fix")]
    );
    assert_eq!(stored(&p, "T-1")["commit"], json!(sha));
    // By its ID's start, too
    let mut p = plain();
    assert!(record_commit(&mut p, Some(&named.handle()), &tid("T-1"), &short).is_ok());
}

#[test]
fn a_commit_whose_message_names_another_task_is_recorded_with_a_hint() {
    let mut p = plain();
    assert_eq!(
        hint_for(&mut p, "T-1", "fix(T-12): another").as_deref(),
        Some(HINT)
    );
}

#[test]
fn a_recorded_commit_says_its_hint_under_it_and_no_trailing_space_without_a_summary() {
    let recorded = RecordedCommit {
        task: tid("T-1"),
        commit: atm_common::CommitSha::parse("0123456789abcdef0123456789abcdef01234567").unwrap(),
        summary: String::new(),
        recorded: true,
        hint: Some(HINT.into()),
    };
    assert_eq!(
        recorded.lines(),
        ["T-1: recorded 0123456".to_string(), format!("  {HINT}")]
    );
}

#[test]
fn with_task_keys_the_key_an_earlier_prefixs_key_or_an_alias_names_the_task() {
    let uuid = "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    let mut p = project(
        json!({"format": 2, "key": "ATM", "key_history": ["OLD"]}),
        json!([{"id": uuid, "number": 7, "name": "Keyed", "type": "feature", "status": "in_progress", "aliases": ["ATM-3"]}]),
        json!([]),
        json!({}),
        "claude:me",
    );
    for message in [
        "feat(ATM-7): x",
        "feat(OLD-7): x",
        "feat(ATM-3): x",
        &format!("x ({uuid})"),
    ] {
        assert_eq!(hint_for(&mut p, uuid, message), None, "{message}");
    }
    // Named by none: the hint shows its key
    assert_eq!(
        hint_for(&mut p, uuid, "feat(ATM-8): x").as_deref(),
        Some("its message doesn't mention ATM-7: is it the task's commit?")
    );
}

#[test]
fn a_commit_is_recorded_only_when_it_is_one_on_the_current_branch() {
    let mut p = plain();
    let off_branch = with_commit("abc1234", "fix(T-1)", false);
    let refused = |vcs: &FakeRepository, rev: &str, p: &mut Project| {
        record_commit(p, Some(&vcs.handle()), &tid("T-1"), rev).unwrap_err()
    };
    let option = refused(&off_branch, "--all", &mut p);
    assert!(matches!(option, Error::Invalid(_)));
    assert_eq!(
        option.to_string(),
        "--record takes a revision, not an option: '--all'"
    );
    assert_eq!(
        refused(&off_branch, "nope", &mut p).to_string(),
        "no commit nope in this repository"
    );
    assert_eq!(
        refused(&off_branch, "abc1234", &mut p).to_string(),
        format!(
            "{} is not on the current branch (an ancestor of HEAD)",
            sha().1
        )
    );
    assert_eq!(
        record_commit(&mut p, None, &tid("T-1"), "abc1234")
            .unwrap_err()
            .to_string(),
        "atm vcs commit needs a git repository"
    );
    assert_eq!(stored(&p, "T-1").get("commit"), None);
}
