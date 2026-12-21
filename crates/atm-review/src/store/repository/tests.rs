//! ADR-018 §7: reviews read beside the repository have their commit rounds' files, which the review folder (a store of
//! the test's own, its seam) doesn't keep; writes reach the store as they are. Over the fake repository.

use atm_common::ObjectId;
use atm_common::test_dir::TestDir;
use atm_vcs::Vcs;
use atm_vcs::fake::{FakeRepository, id};

use super::RepositoryReviews;
use crate::folder::FileStore;
use crate::model::{
    Actor, FileChange, FileStatus, Patch, ReviewFilter, ReviewRef, RoundKind, Status,
};
use crate::rounds::COMMIT_ROUND_FORMAT;
use crate::store::{NewReview, NewRound, ReviewStore};
use crate::test_support::file_store;

/// `HEAD`'s history: a (a.rs), b (a.rs changed), c (c.rs added)
fn vcs() -> Vcs {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"a\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"b\n"))]);
    repo.commit_on_head("c", "c", &[("c.rs", Some(b"c\n"))]);
    repo.handle()
}

fn at(commit: &str) -> NewRound {
    NewRound {
        kind: RoundKind::Commit {
            commit: id(commit).to_string(),
            version: COMMIT_ROUND_FORMAT,
        },
        submodule: None,
        files: Vec::new(),
        patch: Patch::default(),
        by: Actor::from("claude:1"),
        note: None,
    }
}

fn file(path: &str, status: FileStatus) -> FileChange {
    FileChange {
        path: path.into(),
        status,
        binary: false,
    }
}

/// A review folder store in `dir` holding one review, baseline a, its first round at b
fn store(dir: &TestDir) -> (FileStore, ReviewRef) {
    let mut store = file_store(&dir.path().join(".agentic-task-manager"));
    let header = store
        .create_review(NewReview {
            title: "Commits".into(),
            summary: String::new(),
            tasks: Vec::new(),
            author: Some(Actor::from("claude:1")),
            reviewers: Vec::new(),
            baseline: Some(ObjectId::parse(id("a").as_ref()).unwrap()),
            status: Status::Waiting,
            first: at("b"),
        })
        .unwrap();
    (store, header.reference)
}

/// A review, the reviews and a first round, each read with its commit rounds' files; the store alone has none
#[test]
fn every_read_of_a_review_has_its_commit_rounds_files() {
    let dir = TestDir::new();
    let (held, reference) = store(&dir);
    assert_eq!(held.get_review(&reference).unwrap().rounds[0].files, []);
    let reviews = RepositoryReviews::new(held, vcs());
    let expected = vec![file("a.rs", FileStatus::Modified)];
    let review = reviews.get_review(&reference).unwrap();
    assert_eq!(review.rounds[0].files, expected);
    assert_eq!(reviews.reviews().unwrap()[0].rounds[0].files, expected);
    assert_eq!(reviews.first_round(&review.header).unwrap().files, expected);
    // What isn't a review whole is the store's, as it is
    let listed = reviews.list_reviews(&ReviewFilter::default()).unwrap();
    assert_eq!(listed, vec![review.header.clone()]);
    assert_eq!(reviews.revision(), reviews.store.revision());
    assert_eq!(
        reviews.listed(&ReviewFilter::default()).unwrap(),
        reviews.store.listed(&ReviewFilter::default()).unwrap()
    );
    assert_eq!(
        reviews.added_in(&review.header),
        reviews.store.added_in(&review.header)
    );
    assert_eq!(reviews.problems().unwrap(), Vec::<String>::new());
    assert_eq!(reviews.unreadable().unwrap().len(), 0);
    let first = ReviewStore::first_round(&reviews, &review.header).unwrap();
    assert_eq!(first.number, 1);
}

/// A first round of a review that isn't there is none
#[test]
fn a_first_round_of_a_review_that_isnt_there_is_none() {
    let dir = TestDir::new();
    let (held, reference) = store(&dir);
    let reviews = RepositoryReviews::new(held, vcs());
    let mut header = reviews.get_review(&reference).unwrap().header;
    header.id = crate::model::ReviewId("01a2ffff-0000-7000-8000-000000000000".into());
    assert_eq!(reviews.first_round(&header), None);
}

/// Every write reaches the store, and what it wrote is read back through it
#[test]
fn writes_reach_the_store() {
    let dir = TestDir::new();
    let (held, reference) = store(&dir);
    let mut reviews = RepositoryReviews::new(held, vcs());
    let id = reviews.get_review(&reference).unwrap().header.id;
    let by = Actor::from("claude:1");
    let hakan = Actor::from("Hakan");
    let added = reviews.add_round(&id, at("c")).unwrap();
    assert_eq!(added.round.number, 2);
    reviews.set_status(&id, Status::Approved, &hakan).unwrap();
    reviews.edit_summary(&id, "Renamed", "Said more.").unwrap();
    reviews.set_tasks(&id, Vec::new()).unwrap();
    reviews.set_author(&id, &by).unwrap();
    let anchor = crate::model::Anchor {
        round: Some(1),
        ..crate::model::Anchor::default()
    };
    let chain = reviews
        .add_comment(&id, anchor.clone(), "Why?", &hakan)
        .unwrap();
    reviews.reply(&id, &chain.comment, "Because.", &by).unwrap();
    reviews
        .edit_comment(&id, &chain.comment, "Why so?")
        .unwrap();
    reviews.resolve(&id, &chain.comment, true, &hakan).unwrap();
    reviews.add_poke(&id, anchor, "Any news?", &hakan).unwrap();
    let review = reviews.get_review(&reference).unwrap();
    assert_eq!(
        (review.header.status, review.header.title.as_str()),
        (Status::Approved, "Renamed")
    );
    assert_eq!(
        review.rounds[1].files,
        vec![file("c.rs", FileStatus::Added)]
    );
    assert_eq!(
        reviews.get_comment(&id, &chain.comment).unwrap().body,
        "Why so?"
    );
    assert_eq!(
        reviews
            .list_comments(&id, &crate::model::CommentFilter::default())
            .unwrap()
            .len(),
        2
    );
    assert!(
        reviews.round_diff(&id, 2).is_err(),
        "a commit round has none"
    );
    let _watching = reviews.subscribe(std::sync::Arc::new(|| {})).unwrap();
}

/// A rewrite recorded through it is the store's
#[test]
fn rewrites_reach_the_store() {
    use crate::code_review::{
        CommitId, CommitPair, HistoryEdit, LineMoves, Rewrite, RewriteSource,
    };
    let dir = TestDir::new();
    let (held, _) = store(&dir);
    let mut reviews = RepositoryReviews::new(held, vcs());
    let rewrite = Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Amend,
        },
        pairs: vec![CommitPair {
            old: CommitId::new(id("b")),
            new: Some(CommitId::new(id("c"))),
            line_moves: LineMoves::default(),
        }],
    };
    reviews.record_rewrite(&rewrite).unwrap();
    assert_eq!(reviews.rewrites().unwrap(), [rewrite]);
}
