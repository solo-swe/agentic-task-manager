//! A round's version of the code (CR-520 c13) on atm-vcs's fake repository: a commit is its own files and history; an
//! old round's stored change is the tree it makes on its base, with no history; and a review of either kind derives
//! its diffs from the versions, attributing only between commits.

use atm_common::review::Patch;
use atm_common::{Actor, Instant, TaskHandle};
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{ChangeKind, DiffOptions, MockVersionControl};

use super::super::test_support;
use super::*;
use crate::code_review::{
    ChangeOwners, CodeReview, CommitOwners, Markdown, Round, RoundChange, RoundContent,
    RoundNumber, attribute, changes,
};

/// A change adding `new.rs`, as `git diff` writes one
const ADDS_NEW: &str = "diff --git a/new.rs b/new.rs\nnew file mode 100644\n--- /dev/null\n+++ b/new.rs\n@@ -0,0 +1 @@\n+made\n";

/// `base`, then `a` and `b` on it
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    for name in ["base", "a", "b"] {
        repo.commit_on_head(
            name,
            name,
            &[("f.rs", Some(format!("{name}\n").as_bytes()))],
        );
    }
    repo
}

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn on(name: &str) -> CommitCodeVersion {
    CommitCodeVersion {
        commit: commit(name),
    }
}

fn stored(base: &str, patch: &str) -> DiffCodeVersion {
    DiffCodeVersion {
        base: Some(commit(base)),
        patch: Patch(patch.to_string()),
    }
}

fn n(number: u32) -> RoundNumber {
    RoundNumber::new(number).unwrap()
}

fn round(number: u32, version: Box<dyn CodeVersion>) -> Round {
    Round {
        content: RoundContent {
            number: n(number),
            version,
            note: Markdown::new("n"),
            by: Actor::named("claude:7"),
        },
        at: Instant::parse("2026-12-21T10:00:00Z").unwrap(),
    }
}

fn review() -> CodeReview {
    CodeReview::new(
        test_support::identity("CR-7"),
        test_support::waiting_data(),
        vec![TaskHandle::parse("ATM-1080").unwrap()],
        commit("base"),
    )
}

#[test]
fn a_commit_is_its_own_files_and_history() {
    let vcs = history().handle();
    let version = on("a");
    assert_eq!(
        version.tree(&*vcs).unwrap(),
        VersionTree::Commit(commit("a"))
    );
    assert_eq!(version.commit(), Some(&commit("a")));
    assert_eq!(version.history_point(), Some(&commit("a")));
}

/// Its files are its base's with the change applied, made the same every time; it has no commit, and its history is
/// its base's
#[test]
fn a_stored_change_is_the_tree_it_makes_on_its_base_with_no_history_of_its_own() {
    let vcs = history().handle();
    let version = stored("a", ADDS_NEW);
    let tree = version.tree(&*vcs).unwrap();
    let VersionTree::Tree(object) = &tree else {
        panic!("a tree, not {tree:?}");
    };
    assert_eq!(version.tree(&*vcs).unwrap(), tree, "the same tree again");
    assert_eq!(tree.commit(), None);
    assert_eq!(tree.rev().as_str(), object.to_string());
    assert_eq!(
        vcs.file_in(&tree.rev(), "new.rs").as_deref(),
        Some("made\n")
    );
    assert_eq!(vcs.file_in(&tree.rev(), "f.rs").as_deref(), Some("a\n"));
    assert_eq!(version.commit(), None);
    assert_eq!(version.history_point(), Some(&commit("a")));
}

/// Files reviewed whole: a change on no files is those files alone, with no history, and a review of them starts at
/// no files (the empty change), after which any commit may be a round
#[test]
fn a_change_on_no_files_is_its_files_alone_and_any_commit_comes_after_it() {
    let vcs = history().handle();
    let vcs = &*vcs;
    let whole = DiffCodeVersion {
        base: None,
        patch: Patch(ADDS_NEW.to_string()),
    };
    let tree = whole.tree(vcs).unwrap();
    assert_eq!(
        vcs.file_in(&tree.rev(), "new.rs").as_deref(),
        Some("made\n")
    );
    assert_eq!(vcs.file_in(&tree.rev(), "f.rs"), None, "nothing else");
    assert_eq!((whole.commit(), whole.history_point()), (None, None));
    let nothing = DiffCodeVersion {
        base: None,
        patch: Patch::default(),
    };
    let mut review = CodeReview::starting_at(
        test_support::identity("CR-9"),
        test_support::waiting_data(),
        Vec::new(),
        Box::new(nothing.clone()),
    );
    assert!(review.baseline().same_as(&nothing));
    review.restore_round(round(1, Box::new(whole))).unwrap();
    let first = review.recipe(n(1), &DiffOptions::default(), vcs).unwrap();
    assert_eq!(first.from, nothing.tree(vcs).unwrap(), "from no files");
    assert_eq!(first.to, tree);
    review
        .add_round(
            commit("base"),
            Markdown::new("n"),
            (
                Actor::named("claude:7"),
                Instant::parse("2026-12-21T11:00:00Z").unwrap(),
            ),
            vcs,
        )
        .unwrap();
    assert_eq!(review.rounds().len(), 2);
}

/// A change that doesn't apply to its base, or a base version control hasn't: its error
#[test]
fn a_stored_change_that_cant_be_made_is_version_controls_error() {
    let vcs = history().handle();
    let wrong = "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -1 +1 @@\n-not there\n+x\n";
    assert!(stored("a", wrong).tree(&*vcs).is_err());
    let mut mock = MockVersionControl::new();
    mock.expect_tree_after()
        .times(1)
        .returning(|_, _, _| Err(atm_common::Error::failed("git apply failed")));
    assert_eq!(
        stored("gone", ADDS_NEW)
            .tree(&mock)
            .unwrap_err()
            .to_string(),
        "git apply failed"
    );
}

/// Two versions are the same only when they are of one kind with the same parts; a copy is the same
#[test]
fn versions_are_the_same_only_of_one_kind_with_the_same_parts() {
    let versions: Vec<Box<dyn CodeVersion>> = vec![
        Box::new(on("a")),
        Box::new(on("b")),
        Box::new(stored("a", ADDS_NEW)),
        Box::new(stored("b", ADDS_NEW)),
        Box::new(stored("a", "")),
    ];
    for (i, one) in versions.iter().enumerate() {
        for (j, other) in versions.iter().enumerate() {
            assert_eq!(one.same_as(&**other), i == j, "{one:?} and {other:?}");
        }
        assert!(one.clone().same_as(&**one), "a copy of {one:?}");
    }
    assert_eq!(round(1, Box::new(on("a"))), round(1, Box::new(on("a"))));
    assert_ne!(round(1, Box::new(on("a"))), round(1, Box::new(on("b"))));
    assert_ne!(
        round(1, Box::new(on("a"))),
        round(1, Box::new(stored("a", "")))
    );
}

/// A review with an old round: its diffs run from and to the tree it made, its changes are the stored change's, and
/// nothing in it is attributed (no history), while a later commit round's start is that tree too
#[test]
fn an_old_rounds_diffs_run_through_the_tree_it_made_and_attribute_nothing() {
    let vcs = history().handle();
    let vcs = &*vcs;
    let options = DiffOptions::default();
    let mut review = review();
    review
        .restore_round(round(1, Box::new(stored("a", ADDS_NEW))))
        .unwrap();
    let made = stored("a", ADDS_NEW).tree(vcs).unwrap();
    let first = review.recipe(n(1), &options, vcs).unwrap();
    assert_eq!(
        (&first.from, &first.to),
        (&VersionTree::Commit(commit("base")), &made)
    );
    let paths: Vec<String> = changes(&first, vcs)
        .unwrap()
        .into_iter()
        .map(|change| match change {
            RoundChange::File(file) => format!("{:?}", file.kind),
            RoundChange::Pointer(pointer) => pointer.path.to_string(),
        })
        .collect();
    assert_eq!(paths.len(), 2, "f.rs changed by a, new.rs added: {paths:?}");
    for owners in attribute(&first, vcs, &CommitOwners::default()).unwrap() {
        let ChangeOwners::File(file) = owners else {
            panic!("no submodule here");
        };
        assert!(file.lines.is_empty() && file.deleted.is_empty(), "{file:?}");
    }
    // A round after it starts at its tree, and comes after its base's history
    review
        .add_round(
            commit("b"),
            Markdown::new("n"),
            (
                Actor::named("claude:7"),
                Instant::parse("2026-12-21T11:00:00Z").unwrap(),
            ),
            vcs,
        )
        .unwrap();
    let second = review.recipe(n(2), &options, vcs).unwrap();
    assert_eq!(
        (&second.from, &second.to),
        (&made, &VersionTree::Commit(commit("b")))
    );
    assert!(
        changes(&second, vcs).unwrap().iter().any(
            |c| matches!(c, RoundChange::File(f) if matches!(f.kind, ChangeKind::Deleted { .. }))
        ),
        "new.rs, which b hasn't, is deleted"
    );
}

/// A round read back where another comes is refused, the review left as it was
#[test]
fn a_round_read_back_out_of_place_is_refused() {
    let mut review = review();
    let error = review
        .restore_round(round(2, Box::new(on("a"))))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "CR-7: round 2 read back where round 1 comes"
    );
    assert_eq!(review.rounds(), []);
    review.restore_round(round(1, Box::new(on("a")))).unwrap();
    assert_eq!(review.rounds().len(), 1);
}
