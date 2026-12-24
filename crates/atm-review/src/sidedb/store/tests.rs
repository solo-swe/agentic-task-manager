//! The review store on sidedb: what every store promises (the contract), and its own cases: no database until created,
//! items it can't read named, its revision moving with each write, its feed, its lock, the author of its writes, and
//! two replicas' reviews, rounds, chains and comments taken apart settled and kept so.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use atm_common::review::ChainId;
use atm_common::test_dir::TestDir;
use atm_fs::sidedb::lines::ItemOp;
use sidedb::{InMemoryRepository, SyncOptions};

use super::*;
use crate::code_review::{CommentKind, CommentState, Markdown, RoundNumber};
use crate::model::Status;
use crate::records::{place_of, round_content};
use crate::sidedb::schema::{CHAIN, DEFAULT_DATABASE, REVIEW, ROUND};
use crate::store_contract as contract;
use crate::test_support::{fixed_clock, opened, stored_round};

type Store = SidedbReviewStore<InMemoryRepository>;

fn store_in(repo: InMemoryRepository) -> Store {
    SidedbReviewStore::of(
        repo,
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
        fixed_clock(),
    )
}

/// A store, its database made by its first write
fn store() -> Store {
    store_in(InMemoryRepository::new())
}

#[test]
fn an_empty_store_lists_and_finds_nothing() {
    contract::an_empty_store_lists_and_finds_nothing(&mut store());
}

#[test]
fn a_new_review_is_kept_numbered_with_its_first_round() {
    contract::a_new_review_is_kept_numbered_with_its_first_round(&mut store());
}

#[test]
fn a_new_live_review_is_kept_with_its_baseline_and_no_round() {
    contract::a_new_live_review_is_kept_with_its_baseline_and_no_round(&mut store());
}

#[test]
fn a_review_is_read_in_the_model_by_its_reference_or_id() {
    contract::a_review_is_read_in_the_model_by_its_reference_or_id(&mut store());
}

#[test]
fn reviews_are_listed_newest_first_and_filtered() {
    contract::reviews_are_listed_newest_first_and_filtered(&mut store());
}

#[test]
fn a_new_review_with_rounds_or_chains_is_refused() {
    contract::a_new_review_with_rounds_or_chains_is_refused(&mut store());
}

#[test]
fn what_it_keeps_is_stamped_by_the_store() {
    contract::what_it_keeps_is_stamped_by_the_store(&mut store());
}

#[test]
fn a_taken_id_is_the_next_free_one() {
    contract::a_taken_id_is_the_next_free_one(&mut store());
}

#[test]
fn a_reviews_header_and_rounds_are_changed_as_asked() {
    contract::a_reviews_header_and_rounds_are_changed_as_asked(&mut store());
}

#[test]
fn comments_are_kept_replied_to_edited_and_resolved() {
    contract::comments_are_kept_replied_to_edited_and_resolved(&mut store());
}

#[test]
fn a_draft_is_a_comment_kept_unserved_until_published() {
    contract::a_draft_is_a_comment_kept_unserved_until_published(&mut store());
}

#[test]
fn a_review_imported_is_kept_whole_and_replaces_its_own() {
    contract::a_review_imported_is_kept_whole_and_replaces_its_own(&mut store());
}

#[test]
fn writes_answer_with_what_they_changed_and_the_version() {
    contract::writes_answer_with_what_they_changed_and_the_version(&mut store());
}

#[test]
fn every_method_on_a_review_it_hasnt_is_not_found() {
    contract::every_method_on_a_review_it_hasnt_is_not_found(&mut store());
}

#[test]
fn rewrites_are_recorded_once_by_name_and_listed_by_it() {
    contract::rewrites_are_recorded_once_by_name_and_listed_by_it(&mut store());
}

fn by() -> Actor {
    Actor::from("claude:A")
}

/// A review by `by()` of a commit, kept in `store`: the review as kept
fn keep_review(store: &mut Store, title: &str) -> ReviewModel {
    let review = opened(
        title,
        Status::Waiting,
        &[],
        Some(&by()),
        Some(&"a1".repeat(20)),
    );
    let first = round_content(&review, &stored_round(Some(&"a1".repeat(20)), "", &by())).unwrap();
    store.create_code(review, first).unwrap()
}

/// A remark `id` by `by()`
fn remark(id: &str, body: &str) -> CommentContent {
    CommentContent {
        id: CommentId(id.into()),
        kind: CommentKind::Remark,
        author: by(),
        body: Markdown::new(body),
        state: CommentState::Published,
    }
}

/// Chain `chain` started on `review` in `store` with remark `comment`
fn start(store: &mut Store, review: &ReviewModel, chain: &str, comment: &str) -> ChainRevision {
    store
        .add_chain(
            &review.identity().id,
            ChainId(chain.into()),
            place_of(review, &crate::model::Anchor::default()),
            remark(comment, "Here."),
        )
        .unwrap()
}

/// `lines` written to `store`'s database as they are, by no rule of the store's
fn import_raw(store: &Store, lines: &[ImportLine]) -> Vec<ItemId> {
    store.write(lines).unwrap()
}

/// A line creating an item of `kind` holding `fields`
fn created(kind: &'static str, fields: &[(&str, Scalar)]) -> ImportLine {
    ImportLine {
        target: LineTarget::Create(kind),
        ops: fields
            .iter()
            .map(|(field, value)| ItemOp::Set {
                field: (*field).to_owned(),
                value: value.clone(),
            })
            .collect(),
    }
}

/// A project's reviews have no database until they are first written or followed: until then there are none, and
/// nothing is created by a read
#[test]
fn its_database_is_made_by_its_first_write_or_subscription() {
    let mut store = store();
    assert_eq!(store.list(&ReviewFilter::default()).unwrap(), []);
    assert_eq!(store.unreadable().unwrap(), []);
    assert_eq!(store.revision(), Revision::counted(0));
    assert!(
        store.repo.database(DEFAULT_DATABASE).is_err(),
        "a read creates nothing"
    );
    keep_review(&mut store, "One");
    assert!(store.repo.database(DEFAULT_DATABASE).is_ok());
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 1);
    // Followed before it was written: created to be followed
    let followed = store_in(InMemoryRepository::new());
    drop(followed.subscribe(Arc::new(|| {})).unwrap());
    assert!(followed.db().is_some());
    // A rewrite recorded first creates it too
    let mut rewritten = store_in(InMemoryRepository::new());
    rewritten.record_rewrite(&rewrite()).unwrap();
    assert_eq!(rewritten.rewrites().unwrap(), [rewrite()]);
}

/// A rewrite of one commit
fn rewrite() -> Rewrite {
    Rewrite {
        source: crate::code_review::RewriteSource::Hook {
            edit: crate::code_review::HistoryEdit::Amend,
        },
        pairs: vec![crate::code_review::CommitPair {
            old: CommitId::new(atm_vcs::fake::id("a")),
            new: Some(CommitId::new(atm_vcs::fake::id("b"))),
            line_moves: crate::code_review::LineMoves::default(),
        }],
    }
}

/// Every write moves the revision; a read, or a write refused, doesn't
#[test]
fn the_revision_moves_with_each_write() {
    let mut store = store();
    let empty = store.revision();
    let review = keep_review(&mut store, "One");
    let one = store.revision();
    assert_ne!(one, empty);
    store.list(&ReviewFilter::default()).unwrap();
    assert_eq!(store.revision(), one, "a read writes nothing");
    let gone = ReviewId("gone".into());
    assert!(store.set_data(&gone, review.data().clone()).is_err());
    assert_eq!(store.revision(), one, "a refused write writes nothing");
    start(&mut store, &review, "t1", "c1");
    assert_ne!(store.revision(), one);
}

/// An item atm can't read is named, never left out without a word: a part as an item, a review whose parts don't make
/// one as a review it can't read; the rest is read as it is
#[test]
fn items_it_cant_read_are_named_and_the_rest_read() {
    let mut store = store();
    let good = keep_review(&mut store, "Good");
    let broken = keep_review(&mut store, "Broken");
    start(&mut store, &broken, "t1", "c1");
    // Broken's round 1 replaced by one whose commit isn't a full ID: its chain is made in a round it hasn't
    let round = store
        .read(|snapshot| {
            snapshot
                .items
                .iter()
                .find(|(_, item)| {
                    matches!(item, ReviewItem::Round(r) if r.review == broken.identity().id)
                })
                .map(|(id, _)| *id)
        })
        .unwrap()
        .unwrap();
    import_raw(
        &store,
        &[ImportLine {
            target: LineTarget::Update(round),
            ops: vec![ItemOp::Set {
                field: "version".into(),
                value: Scalar::Map(BTreeMap::from([
                    ("of".into(), Scalar::String("commit".into())),
                    ("commit".into(), Scalar::String("HEAD".into())),
                ])),
            }],
        }],
    );
    // A review item with no ID
    import_raw(
        &store,
        &[created(REVIEW, &[("title", Scalar::String("?".into()))])],
    );
    let listed: Vec<String> = store
        .list(&ReviewFilter::default())
        .unwrap()
        .iter()
        .map(|r| r.data().title.as_str().to_owned())
        .collect();
    assert_eq!(listed, ["Good"]);
    let unreadable = store.unreadable().unwrap();
    assert_eq!(unreadable.len(), 1);
    assert_eq!(unreadable[0].reference, "CR-2");
    assert!(unreadable[0].problem.contains("round"), "{unreadable:?}");
    let problems = store.problems().unwrap();
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("(round)")));
    assert!(problems.iter().any(|p| p.contains("(review)")));
    assert!(problems.iter().any(|p| p.starts_with("CR-2 ")));
    let refused = store
        .review(&ReviewRef::numbered(2))
        .unwrap_err()
        .to_string();
    assert!(refused.contains("can't be read"), "{refused}");
    assert_eq!(store.review(&good.identity().reference).unwrap(), good);
}

#[test]
fn a_subscription_is_told_of_each_write() {
    let mut store = store();
    let told = Arc::new(AtomicUsize::new(0));
    let count = told.clone();
    let (tell, received) = std::sync::mpsc::channel();
    let subscription = store
        .subscribe(Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            let _ = tell.send(());
        }))
        .unwrap();
    keep_review(&mut store, "One");
    received
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("told of the write");
    assert!(told.load(Ordering::Relaxed) >= 1);
    drop(subscription);
}

/// Writes take the store's lock, in its folder
#[test]
fn a_store_with_a_lock_folder_writes_under_its_lock() {
    let dir = TestDir::new();
    let mut store = SidedbReviewStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(Some("reviews"), DEFAULT_DATABASE),
        Some(dir.path().join("locks")),
        fixed_clock(),
    );
    let review = keep_review(&mut store, "One");
    start(&mut store, &review, "t1", "c1");
    assert!(dir.path().join("locks").is_dir());
    assert_eq!(store.list(&ReviewFilter::default()).unwrap().len(), 1);
}

/// What sidedb refuses, and a lock folder that can't be made, are said as failures, writing nothing; it names its
/// database; and nothing an older atm wrote is in a database of reviews
#[test]
fn a_refused_write_says_why_and_there_is_nothing_older_to_convert() {
    let mut store = store();
    assert!(format!("{store:?}").contains("atm-reviews"));
    assert_eq!(store.reach(), ReviewReach::EveryCopy);
    keep_review(&mut store, "One");
    let before = store.revision();
    let refused = store
        .write(&[created("task", &[("n", Scalar::Int(1))])])
        .unwrap_err()
        .to_string();
    assert!(refused.starts_with("the reviews on sidedb: "), "{refused}");
    assert_eq!(store.revision(), before);
    // Rewrites listed among the reviews' items
    assert_eq!(store.rewrites().unwrap(), []);
    let vcs = atm_vcs::Vcs::new(Arc::new(atm_vcs::MockVersionControl::new()));
    assert_eq!(store.convert_older(&vcs).unwrap(), []);
    let dir = TestDir::new();
    let file = dir.path().join("a file");
    std::fs::write(&file, "").unwrap();
    let mut locked = SidedbReviewStore::of(
        InMemoryRepository::new(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        Some(file.join("locks")),
        fixed_clock(),
    );
    let review = opened(
        "Two",
        Status::Waiting,
        &[],
        Some(&by()),
        Some(&"a1".repeat(20)),
    );
    let first = round_content(&review, &stored_round(None, "", &by())).unwrap();
    assert!(locked.create_code(review, first).is_err());
    assert_eq!(locked.list(&ReviewFilter::default()).unwrap(), []);
    // A database of that name that isn't the reviews' (its schema has no rewrites): a rewrite refused
    let mut other = store_in(InMemoryRepository::new());
    let notes = sidedb::SchemaChange::first().kind("note", sidedb::KindSchema::new());
    other
        .repo
        .create_with(DEFAULT_DATABASE)
        .schema(&notes)
        .build()
        .unwrap();
    assert!(other.record_rewrite(&rewrite()).is_err());
    assert_eq!(other.rewrites().unwrap(), []);
}

/// A store on a schedule of its own reads and writes as without
#[test]
fn a_store_with_a_sync_interval_reads_and_writes_as_without() {
    let mut store = store().syncing_every(Some(SyncInterval::parse("300").unwrap()));
    let review = keep_review(&mut store, "One");
    start(&mut store, &review, "t1", "c1");
    assert_eq!(
        store.by_id(&review.identity().id).unwrap().chains().len(),
        1
    );
}

/// Each change sidedb records is by atm's actor, once the store writes as one
#[test]
fn each_write_is_recorded_by_atms_actor() {
    let mut store = store();
    store.write_as(&Actor::named("Ada"));
    keep_review(&mut store, "One");
    let db = store.db().unwrap();
    for update in db.changes(&ChangesQuery::new()).unwrap() {
        if let Update::Item { item, .. } = update.unwrap() {
            assert_eq!(item.created_by().map(|a| a.name.as_str()), Some("Ada"));
        }
    }
}

/// `store`'s replica synced with the others, and read again
fn sync(store: &mut Store) {
    for (name, report) in store.repo.sync_with(&SyncOptions::new().now()).unwrap() {
        report.unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    store.db = OnceLock::new();
    store.snapshot = Mutex::new(ItemSnapshot::default());
}

/// Two replicas of one database, each with a store, both holding `here`'s first review
fn replicas() -> (Store, Store, ReviewModel) {
    let first = InMemoryRepository::new();
    let second = first.replica();
    let mut here = store_in(first);
    let review = keep_review(&mut here, "Shared");
    sync(&mut here);
    let mut there = store_in(second);
    sync(&mut there);
    (here, there, review)
}

/// Apart, each replica takes the next round, chain and comment: once synced, every one is read, numbered and named
/// apart the same on both, and the next write keeps them so
#[test]
fn rounds_chains_and_comments_taken_apart_are_settled_and_kept_so() {
    let (mut here, mut there, review) = replicas();
    let id = review.identity().id.clone();
    for store in [&mut here, &mut there] {
        let ReviewModel::Code(code) = store.by_id(&id).unwrap() else {
            panic!("a code review");
        };
        let next = round_content(&code, &stored_round(None, "+x\n", &by())).unwrap();
        store.add_round(&id, next).unwrap();
        let read = store.by_id(&id).unwrap();
        let started = start(store, &read, "t1", "c1");
        store
            .reply(&id, &started.chain.id, remark("c2", "And."))
            .unwrap();
    }
    sync(&mut here);
    sync(&mut there);
    sync(&mut here);
    let settled = here.by_id(&id).unwrap();
    assert_eq!(there.by_id(&id).unwrap(), settled, "the same on both");
    let rounds: Vec<u32> = settled
        .rounds()
        .iter()
        .map(|r| r.content.number.get())
        .collect();
    assert_eq!(rounds, [1, 2, 3]);
    let chains: Vec<(&str, &str, Vec<&str>)> = settled
        .chains()
        .iter()
        .map(|c| {
            (
                c.id.0.as_str(),
                c.first.content.id.0.as_str(),
                c.replies.iter().map(|r| r.content.id.0.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        chains,
        [("t1", "c1", vec!["c2"]), ("t2", "c3", vec!["c4"])],
        "the later chain and its comments under the next free IDs, each reply in its own chain"
    );
    // The next write keeps them so: the items say what is read
    here.resolve(&id, &ChainId("t2".into()), Some(by()))
        .unwrap();
    let kept: Vec<(String, String)> = here
        .read(|snapshot| {
            snapshot
                .items
                .values()
                .filter_map(|item| match item {
                    ReviewItem::Chain(c) => Some((c.id.0.clone(), c.comment.0.clone())),
                    _ => None,
                })
                .collect()
        })
        .unwrap();
    assert!(kept.contains(&("t2".into(), "c3".into())), "{kept:?}");
    let numbers: Vec<RoundNumber> = here
        .read(|snapshot| {
            snapshot
                .items
                .values()
                .filter_map(|item| match item {
                    ReviewItem::Round(r) => Some(r.number),
                    _ => None,
                })
                .collect()
        })
        .unwrap();
    assert_eq!(
        numbers.iter().map(|n| n.get()).max(),
        Some(3),
        "{numbers:?}"
    );
    let resolved = here.by_id(&id).unwrap();
    assert!(resolved.chains()[1].resolution.is_some());
    assert_eq!(resolved.chains()[1].replies.len(), 1);
}

/// Two reviews opened apart under one number keep it, as CR-n.1 and CR-n.2 in the order they were created; CR-n names
/// both
#[test]
fn two_reviews_of_one_number_are_told_apart() {
    let (mut here, mut there, _) = replicas();
    let mine = keep_review(&mut here, "Mine");
    let theirs = keep_review(&mut there, "Theirs");
    assert_eq!(mine.identity().number, theirs.identity().number);
    sync(&mut here);
    sync(&mut there);
    sync(&mut here);
    let references: Vec<String> = here
        .list(&ReviewFilter::default())
        .unwrap()
        .iter()
        .map(|r| r.identity().reference.0.clone())
        .collect();
    assert!(references.contains(&"CR-2.1".to_owned()), "{references:?}");
    assert!(references.contains(&"CR-2.2".to_owned()), "{references:?}");
    let clash = here.review(&ReviewRef::numbered(2)).unwrap_err();
    assert!(matches!(clash, Error::Invalid(_)), "{clash}");
    assert!(here.review(&ReviewRef("CR-2.1".into())).is_ok());
}

/// A reply whose chain was removed on another replica is left out, and the next write deletes it
#[test]
fn a_reply_whose_chain_is_gone_is_left_out() {
    let (mut here, mut there, review) = replicas();
    let id = review.identity().id.clone();
    let started = start(&mut here, &review, "t1", "c1");
    sync(&mut here);
    sync(&mut there);
    there
        .reply(&id, &started.chain.id, remark("c2", "Late."))
        .unwrap();
    here.remove_comment(&id, &CommentId("c1".into())).unwrap();
    sync(&mut there);
    sync(&mut here);
    sync(&mut there);
    assert_eq!(here.by_id(&id).unwrap().chains(), []);
    here.set_data(&id, review.data().clone()).unwrap();
    let replies = here
        .read(|snapshot| {
            snapshot
                .items
                .values()
                .filter(|item| matches!(item, ReviewItem::Comment(_)))
                .count()
        })
        .unwrap();
    assert_eq!(replies, 0, "deleted by the next write");
}

/// Kept as each kind's items: a review with a round and a chain is three items, a reply a fourth
#[test]
fn a_review_is_kept_as_its_items() {
    let mut store = store();
    let review = keep_review(&mut store, "One");
    let started = start(&mut store, &review, "t1", "c1");
    store
        .reply(
            &review.identity().id,
            &started.chain.id,
            remark("c2", "And."),
        )
        .unwrap();
    let kinds: Vec<&str> = store
        .read(|snapshot| snapshot.items.values().map(ReviewItem::kind).collect())
        .unwrap();
    for kind in [REVIEW, ROUND, CHAIN, crate::sidedb::schema::COMMENT] {
        assert_eq!(
            kinds.iter().filter(|k| **k == kind).count(),
            1,
            "{kind}: {kinds:?}"
        );
    }
}
