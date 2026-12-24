//! Two machines on one review (ATM-1212): two clones of one project, each with its reviews on sidedb, synced through
//! their remote by git. What each wrote apart (comments, replies, resolutions, a round, a chain under a number the
//! other took too) is all kept after a sync and read the same on both; a draft is its author's on both; a clone that
//! hasn't synced since the other made the reviews' database pulls it rather than making one of its own.

use std::path::{Path, PathBuf};

use atm_common::ProjectConfig;
use atm_common::test_dir::TestDir;
use atm_fs::git::Git;

use super::*;
use crate::code_review::CommentState;
use crate::model::Status;
use crate::records::round_content;
use crate::rules::{Reviews, on_the_review};
use crate::test_support::{fixed_clock, opened, stored_round};

type Store = SidedbReviewStore<GitRepository>;

/// git, in `dir`, told to succeed.
fn git(dir: &Path, args: &[&str]) {
    assert!(Git::system().ask(args, dir).is_some(), "git {args:?}");
}

/// A clone `name` of `remote`, by `who`.
fn clone(dir: &Path, remote: &Path, name: &str, who: &str) -> PathBuf {
    git(dir, &["clone", "-q", remote.to_str().unwrap(), name]);
    let root = dir.join(name);
    git(&root, &["config", "user.name", who]);
    git(&root, &["config", "user.email", "someone@example.invalid"]);
    root
}

/// A remote and two clones of it, Ada's and Bo's, the first's commit pushed and pulled by the second.
fn machines(dir: &Path) -> (PathBuf, PathBuf) {
    let remote = dir.join("remote.git");
    git(
        dir,
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            remote.to_str().unwrap(),
        ],
    );
    let ada = clone(dir, &remote, "ada", "Ada");
    std::fs::write(ada.join("a.txt"), "one\n").unwrap();
    git(&ada, &["add", "a.txt"]);
    git(&ada, &["commit", "-q", "-m", "start"]);
    git(&ada, &["push", "-q", "origin", "main"]);
    let bo = clone(dir, &remote, "bo", "Bo");
    (ada, bo)
}

/// The project at `root`'s reviews on sidedb, written by `who`.
fn store(root: &Path, who: &Actor) -> Store {
    let mut store = Store::open(&ProjectConfig::default().at(root), fixed_clock()).unwrap();
    store.write_as(who);
    store
}

/// `store`'s replica synced through the remote, as sidedb's schedule does it: by the store's own handle.
fn sync(store: &Store) {
    let db = store.db().expect("a database to sync");
    db.sync_with(&SyncOptions::new().now()).unwrap();
}

fn agent() -> Actor {
    Actor::from("claude:A")
}

fn ada() -> Actor {
    Actor::from("Ada")
}

fn bo() -> Actor {
    Actor::from("Bo")
}

/// A review by the agent, of a commit, opened in `store`: its reference.
fn open_review(store: &mut Store, title: &str) -> ReviewRef {
    let commit = "a1".repeat(20);
    let review = opened(title, Status::Waiting, &[], Some(&agent()), Some(&commit));
    let first = round_content(&review, &stored_round(Some(&commit), "", &agent())).unwrap();
    store
        .create_code(review, first)
        .unwrap()
        .identity()
        .reference
        .clone()
}

/// The next round of the review `reference` names, added in `store`.
fn add_round(store: &mut Store, reference: &ReviewRef) {
    let ReviewModel::Code(code) = store.review(reference).unwrap() else {
        panic!("a code review");
    };
    let next = round_content(&code, &stored_round(None, "+x\n", &agent())).unwrap();
    store.add_round(&code.identity().id, next).unwrap();
}

/// Each chain of `review`: its ID, whether resolved, and each comment's ID, author, body and state.
type ChainSummary = (String, bool, Vec<(String, String, String, CommentState)>);

fn chains(review: &ReviewModel) -> Vec<ChainSummary> {
    review
        .chains()
        .iter()
        .map(|chain| {
            let comments = chain
                .comments()
                .map(|c| {
                    let c = &c.content;
                    (
                        c.id.0.clone(),
                        c.author.to_string(),
                        c.body.as_str().to_owned(),
                        c.state,
                    )
                })
                .collect();
            (chain.id.0.clone(), chain.resolution.is_some(), comments)
        })
        .collect()
}

/// Ada's clone opens a review and comments; Bo's, never synced since, pulls the reviews' database when it first looks.
/// Then apart: Ada resolves her comment, comments again and adds a round; Bo replies, comments and adds a round. After
/// a sync every one of them is kept, read the same on both, the rounds numbered one after another, and the chains and
/// comments both took the same IDs for told apart on both alike.
#[test]
fn comments_replies_and_resolutions_made_apart_are_all_kept_after_a_sync() {
    let dir = TestDir::new();
    let (ada_root, bo_root) = machines(dir.path());
    let mut on_ada = store(&ada_root, &ada());
    let reference = open_review(&mut on_ada, "Shared");
    let review = on_ada.review(&reference).unwrap();
    let anchor = on_the_review(&review);
    let first = Reviews::new(&mut on_ada)
        .comment(&reference, &anchor, "One.", &ada())
        .unwrap();
    sync(&on_ada);

    let mut on_bo = store(&bo_root, &bo());
    assert_eq!(
        on_bo.review(&reference).unwrap(),
        on_ada.review(&reference).unwrap(),
        "pulled when first read"
    );

    // Apart
    let mut reviews = Reviews::new(&mut on_ada);
    let c1 = first.comment.clone();
    reviews.resolve(&reference, &c1, true, &ada()).unwrap();
    reviews
        .comment(&reference, &anchor, "Two, by Ada.", &ada())
        .unwrap();
    add_round(&mut on_ada, &reference);
    let mut reviews = Reviews::new(&mut on_bo);
    reviews.reply(&reference, &c1, "A reply.", &bo()).unwrap();
    reviews
        .comment(&reference, &anchor, "Two, by Bo.", &bo())
        .unwrap();
    add_round(&mut on_bo, &reference);

    sync(&on_bo);
    sync(&on_ada);
    sync(&on_bo);
    let settled = on_ada.review(&reference).unwrap();
    assert_eq!(
        on_bo.review(&reference).unwrap(),
        settled,
        "the same on both"
    );
    let rounds: Vec<u32> = settled
        .rounds()
        .iter()
        .map(|r| r.content.number.get())
        .collect();
    assert_eq!(rounds, [1, 2, 3]);
    let summary = chains(&settled);
    assert_eq!(summary.len(), 3, "{summary:?}");
    let (first_chain, resolved, comments) = &summary[0];
    let said: Vec<(&str, &str)> = comments
        .iter()
        .map(|(_, author, body, _)| (author.as_str(), body.as_str()))
        .collect();
    assert_eq!(
        (first_chain.as_str(), *resolved, said),
        ("t1", true, vec![("Ada", "One."), ("Bo", "A reply.")]),
        "resolved on one machine, replied to on the other"
    );
    let mut ids: Vec<&String> = summary
        .iter()
        .flat_map(|(_, _, comments)| comments.iter().map(|c| &c.0))
        .collect();
    assert_eq!(ids.len(), 4);
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 4, "each comment its own ID: {summary:?}");
    assert!(
        summary
            .iter()
            .all(|(_, _, comments)| comments.iter().all(|c| c.3 == CommentState::Published))
    );
    let mut others: Vec<(String, String)> = summary[1..]
        .iter()
        .map(|(id, _, comments)| (id.clone(), comments[0].2.clone()))
        .collect();
    others.sort_by(|a, b| a.1.cmp(&b.1));
    assert_eq!(others.len(), 2);
    assert_eq!(
        [&others[0].1, &others[1].1],
        ["Two, by Ada.", "Two, by Bo."]
    );
    assert_ne!(
        others[0].0, others[1].0,
        "each chain its own ID: {others:?}"
    );

    // What is written next keeps them so, on both
    Reviews::new(&mut on_bo)
        .comment(&reference, &anchor, "Four.", &bo())
        .unwrap();
    sync(&on_bo);
    sync(&on_ada);
    let next = on_ada.review(&reference).unwrap();
    assert_eq!(
        chains(&next)[..3],
        summary[..],
        "unchanged by the next write"
    );
    assert_eq!(chains(&next).len(), 4);
    assert_eq!(on_bo.review(&reference).unwrap(), next);
}

/// Ada drafts a comment on her clone: synced, Bo's clone holds it as Ada's draft, which Bo can't publish or reply to,
/// and Ada, on Bo's machine, can; published there, Ada's own clone shows it published once synced.
#[test]
fn a_draft_is_its_authors_on_both_machines() {
    let dir = TestDir::new();
    let (ada_root, bo_root) = machines(dir.path());
    let mut on_ada = store(&ada_root, &ada());
    let reference = open_review(&mut on_ada, "Drafted");
    let anchor = on_the_review(&on_ada.review(&reference).unwrap());
    let draft = Reviews::new(&mut on_ada)
        .draft_comment(&reference, &anchor, "Why?", &ada())
        .unwrap();
    let id = draft.comment.clone();
    sync(&on_ada);

    let mut on_bo = store(&bo_root, &bo());
    let held = chains(&on_bo.review(&reference).unwrap());
    assert_eq!(
        held[0].2,
        [(
            "c1".into(),
            "Ada".into(),
            "Why?".into(),
            CommentState::Draft
        )]
    );
    let mut reviews = Reviews::new(&mut on_bo);
    assert!(reviews.publish(&reference, &id, &bo()).is_err(), "not Bo's");
    assert!(
        reviews.reply(&reference, &id, "Because.", &bo()).is_err(),
        "not published"
    );
    reviews.publish(&reference, &id, &ada()).unwrap();
    sync(&on_bo);
    sync(&on_ada);
    let shown = chains(&on_ada.review(&reference).unwrap());
    assert_eq!(shown[0].2[0].3, CommentState::Published);
}

/// Two clones that each opened a review before either synced it: the second writes to the database the first made
/// (shared with its schema as it was made), not one of its own. Once synced, both reviews are on both, under the one
/// number they both took, told apart.
#[test]
fn reviews_opened_on_two_machines_before_either_synced_are_both_kept() {
    let dir = TestDir::new();
    let (ada_root, bo_root) = machines(dir.path());
    let mut on_ada = store(&ada_root, &ada());
    let mut on_bo = store(&bo_root, &bo());
    open_review(&mut on_ada, "Ada's");
    open_review(&mut on_bo, "Bo's");
    sync(&on_ada);
    sync(&on_bo);
    sync(&on_ada);
    for store in [&on_ada, &on_bo] {
        let mut titles: Vec<(String, String)> = store
            .list(&ReviewFilter::default())
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r.identity().reference.0.clone(),
                    r.data().title.as_str().to_owned(),
                )
            })
            .collect();
        titles.sort();
        assert_eq!(
            titles,
            [
                ("CR-1.1".to_owned(), "Ada's".to_owned()),
                ("CR-1.2".to_owned(), "Bo's".to_owned())
            ]
        );
    }
}
