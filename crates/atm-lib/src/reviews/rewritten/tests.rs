//! ATM-1131: a rewrite found as a round is added, on atm-vcs's fake repository. `base` adds a.md (1 2 3); the old
//! branch has `o1` (ATM-1: line 2 is `two`); `n1` is the same change rebased onto `m` (a line put on top), and `o2`
//! goes on from `o1` (no rewrite).

use std::num::NonZeroU32;

use atm_common::review::{ReviewHeader, ReviewId, ReviewRef, Status};
use atm_common::{Actor, Instant};
use atm_vcs::fake::{FakeRepository, id};

use super::*;
use crate::reviews::{Round, RoundKind};

fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("o1", "feat(ATM-1): two", &[("a.md", Some(b"1\ntwo\n3\n"))]);
    repo.commit_on_head(
        "o2",
        "feat(ATM-1): three",
        &[("a.md", Some(b"1\ntwo\nthree\n"))],
    );
    repo.head = Some(id("base"));
    repo.commit_on_head("m", "top", &[("a.md", Some(b"0\n1\n2\n3\n"))]);
    repo.commit_on_head(
        "n1",
        "feat(ATM-1): two",
        &[("a.md", Some(b"0\n1\ntwo\n3\n"))],
    );
    repo
}

fn round(number: u32, kind: RoundKind) -> Round {
    Round {
        number,
        kind,
        submodule: None,
        files: Vec::new(),
        by: Actor::named("claude:1234abcd"),
        at: Instant::parse("2026-12-20T10:00:00Z").unwrap(),
        note: None,
    }
}

fn commit_round(number: u32, name: &str) -> Round {
    round(
        number,
        RoundKind::Commit {
            commit: id(name).to_string(),
            version: NonZeroU32::MIN,
        },
    )
}

fn review(baseline: Option<&str>, rounds: Vec<Round>) -> Review {
    let at = Instant::parse("2026-12-20T10:00:00Z").unwrap();
    Review {
        header: ReviewHeader {
            id: ReviewId("r".into()),
            reference: ReviewRef("CR-1".into()),
            number: 1,
            title: "t".into(),
            status: Status::Waiting,
            tasks: Vec::new(),
            author: None,
            worker: None,
            reviewers: Vec::new(),
            baseline: baseline.map(id),
            created: at,
            updated: at,
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds,
    }
}

#[test]
fn a_round_after_a_rebase_finds_the_rewrite_from_the_baseline() {
    let vcs = history().handle();
    let found = rewrite_before_round(
        &review(Some("base"), vec![commit_round(1, "o1")]),
        &id("n1"),
        &*vcs,
        &CommitOwners::default(),
    )
    .unwrap()
    .unwrap();
    let pairs: Vec<(ObjectId, Option<ObjectId>)> = found
        .pairs
        .iter()
        .map(|p| {
            (
                p.old.object().clone(),
                p.new.as_ref().map(|n| n.object().clone()),
            )
        })
        .collect();
    assert_eq!(pairs, [(id("o1"), Some(id("n1")))]);
    // The old commit's line 2 is the new one's line 3
    let moved = found
        .moved(&atm_vcs::LineOrigin {
            commit: id("o1"),
            path: atm_common::ProjectPath::parse("a.md").unwrap(),
            line: atm_vcs::LineNumber(2),
        })
        .unwrap();
    assert_eq!((moved.commit, moved.line.0), (id("n1"), 3));
}

#[test]
fn no_rewrite_where_history_went_on_or_nothing_says_where_it_starts() {
    let vcs = history().handle();
    let owners = CommitOwners::default();
    let none = |review: Review, head: &str| {
        rewrite_before_round(&review, &id(head), &*vcs, &owners)
            .unwrap()
            .is_none()
    };
    // The branch went on from the last round, or stayed at it
    assert!(none(
        review(Some("base"), vec![commit_round(1, "o1")]),
        "o2"
    ));
    assert!(none(
        review(Some("base"), vec![commit_round(1, "o1")]),
        "o1"
    ));
    // No baseline to pair from
    assert!(none(review(None, vec![commit_round(1, "o1")]), "n1"));
    // The last round ends at no commit (the working copy), or there is none
    assert!(none(
        review(
            Some("base"),
            vec![round(
                1,
                RoundKind::Working {
                    base: id("base").to_string()
                }
            )]
        ),
        "n1"
    ));
    assert!(none(review(Some("base"), Vec::new()), "n1"));
    // The last round's commits are a submodule's: its own history, never asked of the project's repository
    let mut in_submodule = commit_round(1, "o1");
    in_submodule.submodule = Some("lib".into());
    assert!(none(review(Some("base"), vec![in_submodule]), "n1"));
    // The last round is the newest by number, whatever the order kept
    assert!(none(
        review(
            Some("base"),
            vec![commit_round(2, "o2"), commit_round(1, "n1")]
        ),
        "o2"
    ));
}

#[test]
fn the_hook_s_lines_are_two_full_ids_each_and_anything_after_is_left_out() {
    let (o1, n1) = (id("o1"), id("n1"));
    let pairs = hook_pairs(&format!("{o1} {n1}\n\n  {o1} {n1} extra git info  \n")).unwrap();
    assert_eq!(pairs.len(), 2);
    assert_eq!((pairs[0].old.object(), pairs[0].new.object()), (&o1, &n1));
    assert_eq!(hook_pairs("").unwrap(), Vec::new());
    // A line atm can't read refuses the whole input: one ID, a short ID, a name
    for line in [
        format!("{o1}"),
        format!("{o1} abc123"),
        format!("HEAD {n1}"),
    ] {
        let refused = hook_pairs(&format!("{o1} {n1}\n{line}\n")).unwrap_err();
        assert!(
            refused.to_string().contains("two full commit IDs"),
            "{refused}"
        );
    }
}

#[test]
fn the_hook_s_rewrite_is_recorded_once_and_moves_the_chains() {
    use atm_review::ReviewStore;
    use atm_review::code_review::HistoryEdit;
    let project = crate::reviews::test_support::project_on(
        &serde_json::json!([]),
        "Hakan",
        history().handle(),
    );
    let input = format!("{} {}\n", id("o1"), id("n1"));
    let first = record_hook_rewrite(&project, HistoryEdit::Rebase, &input)
        .unwrap()
        .unwrap();
    assert_eq!(
        (first.pairs, first.applied.recording),
        (1, atm_review::RewriteRecording::Recorded)
    );
    assert_eq!(first.rewrite.as_str(), format!("{}-{}", id("o1"), id("n1")));
    assert_eq!(
        crate::reviews::store(&project)
            .unwrap()
            .rewrites()
            .unwrap()
            .len(),
        1
    );
    let again = record_hook_rewrite(&project, HistoryEdit::Rebase, &input)
        .unwrap()
        .unwrap();
    assert_eq!(
        again.applied.recording,
        atm_review::RewriteRecording::AlreadyRecorded
    );
    // Nothing on the input: nothing recorded
    assert_eq!(
        record_hook_rewrite(&project, HistoryEdit::Amend, "\n").unwrap(),
        None
    );
}

#[test]
fn a_project_without_version_control_has_nothing_to_rewrite() {
    let project = crate::reviews::test_support::project(&serde_json::json!([]), "Hakan");
    let input = format!("{} {}\n", id("o1"), id("n1"));
    let refused = record_hook_rewrite(
        &project,
        atm_review::code_review::HistoryEdit::Amend,
        &input,
    )
    .unwrap_err();
    assert!(
        refused.to_string().contains("no version control"),
        "{refused}"
    );
}

#[test]
fn version_control_s_failure_is_the_round_s() {
    let mut vcs = atm_vcs::MockVersionControl::new();
    vcs.expect_is_ancestor()
        .returning(|_, _| Err(atm_common::Error::failed("git failed")));
    let found = rewrite_before_round(
        &review(Some("base"), vec![commit_round(1, "o1")]),
        &id("n1"),
        &vcs,
        &CommitOwners::default(),
    );
    assert!(found.is_err());
}
