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

fn store() -> Store {
    store_in(InMemoryRepository::new())
}

#[test]
fn an_empty_store_lists_and_finds_nothing() {
    contract::an_empty_store_lists_and_finds_nothing(&mut store());
}

#[test]
fn keeping_a_store_with_no_reviews_yet_synced_should_hold_nothing_and_make_no_database() {
    let store = store();
    assert!(store.keep_synced().unwrap().is_none());
    assert!(store.db().unwrap().is_none(), "no database was made");
}

#[test]
fn keeping_reviews_with_no_remote_synced_should_hold_nothing() {
    let mut store = store();
    contract::a_new_review_is_kept_numbered_with_its_first_round(&mut store);
    assert!(store.keep_synced().unwrap().is_none());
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
fn the_statuses_are_those_of_the_reviews_named() {
    contract::the_statuses_are_those_of_the_reviews_named(&mut store());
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
fn a_listing_since_a_time_has_the_reviews_updated_since() {
    contract::a_listing_since_a_time_has_the_reviews_updated_since(&mut store());
}

#[test]
fn the_outlines_are_those_of_the_reviews_listed() {
    contract::the_outlines_are_those_of_the_reviews_listed(&mut store());
}

#[test]
fn reviews_imported_together_are_kept_as_each_alone() {
    contract::reviews_imported_together_are_kept_as_each_alone(&mut store());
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

fn remark(id: &str, body: &str) -> CommentContent {
    CommentContent {
        id: CommentId(id.into()),
        kind: CommentKind::Remark,
        author: by(),
        body: Markdown::new(body),
        state: CommentState::Published,
    }
}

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

#[test]
fn what_waits_on_someone_is_the_reviews_in_play_as_the_default_answers() {
    let mut store = store();
    for (title, status) in [
        ("draft", Status::Draft),
        ("waiting", Status::Waiting),
        ("changes", Status::ChangesRequested),
        ("approved", Status::Approved),
        ("closed", Status::Closed),
    ] {
        let review = opened(title, status, &[], Some(&by()), Some(&"a1".repeat(20)));
        let first =
            round_content(&review, &stored_round(Some(&"a1".repeat(20)), "", &by())).unwrap();
        store.create_code(review, first).unwrap();
    }
    let every_review = store.list(&ReviewFilter::default()).unwrap();
    let mut waiting = 0;
    for me in [by(), Actor::from("Hakan Serce")] {
        let answer = store.waiting_on(&me).unwrap();
        assert_eq!(
            answer,
            crate::waiting::waiting_on(every_review.clone(), &me),
            "{me:?}"
        );
        waiting += answer.len();
    }
    assert!(waiting > 0, "some review waits on someone");
}

#[test]
fn every_review_is_on_no_branch() {
    let mut store = store();
    let review = keep_review(&mut store, "One");
    assert_eq!(store.branch_of(&review.identity().id).unwrap(), None);
    let shared: Arc<std::sync::Mutex<Store>> = Arc::new(std::sync::Mutex::new(store));
    assert_eq!(
        shared.branch_of(&review.identity().id).unwrap(),
        None,
        "held, the same"
    );
}

fn import_raw(store: &Store, lines: &[ImportLine]) -> Vec<ItemId> {
    store.write(lines).unwrap()
}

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
    let followed = store_in(InMemoryRepository::new());
    drop(followed.subscribe(Arc::new(|| {})).unwrap());
    assert!(followed.db().unwrap().is_some());
    let mut rewritten = store_in(InMemoryRepository::new());
    rewritten.record_rewrite(&rewrite()).unwrap();
    assert_eq!(rewritten.rewrites().unwrap(), [rewrite()]);
}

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

#[test]
fn items_it_cant_read_are_named_and_the_rest_read() {
    let mut store = store();
    let good = keep_review(&mut store, "Good");
    let broken = keep_review(&mut store, "Broken");
    start(&mut store, &broken, "t1", "c1");
    let (round, read_at) = store
        .read(|snapshot| {
            snapshot
                .items
                .iter()
                .find(|(_, item)| {
                    matches!(item, ReviewItem::Round(r) if r.review == broken.identity().id)
                })
                .map(|(id, _)| (*id, snapshot.versions[id].clone()))
        })
        .unwrap()
        .unwrap();
    import_raw(
        &store,
        &[ImportLine {
            target: LineTarget::Update(round, read_at),
            ops: vec![ItemOp::Set {
                field: "version".into(),
                value: Scalar::Map(BTreeMap::from([
                    ("of".into(), Scalar::String("commit".into())),
                    ("commit".into(), Scalar::String("HEAD".into())),
                ])),
            }],
        }],
    );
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
    let named = store
        .statuses(&[good.identity().id.clone(), broken.identity().id.clone()])
        .unwrap();
    assert_eq!(
        named.statuses.into_iter().collect::<Vec<_>>(),
        [(good.identity().id.clone(), Status::Waiting)]
    );
    assert_eq!(
        named.unreadable,
        ["CR-2"],
        "the one named that can't be read"
    );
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

#[test]
fn each_write_is_recorded_by_atms_actor() {
    let mut store = store();
    store.write_as(&Actor::named("Ada"));
    keep_review(&mut store, "One");
    let db = store.db().unwrap().unwrap();
    for update in db.changes(&ChangesQuery::new()).unwrap() {
        if let Update::Item { item, .. } = update.unwrap() {
            assert_eq!(item.created_by().map(|a| a.name.as_str()), Some("Ada"));
        }
    }
}

fn sync(store: &mut Store) {
    for (name, report) in store.repo.sync_with(&SyncOptions::new().now()).unwrap() {
        report.unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    store.db = OnceLock::new();
    store.snapshot = Arc::default();
}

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
    let status = mine.data().status;
    let mut by_status: Vec<String> = here
        .list(&ReviewFilter {
            statuses: vec![status],
            ..ReviewFilter::default()
        })
        .unwrap()
        .iter()
        .map(|r| r.identity().reference.0.clone())
        .collect();
    by_status.sort();
    assert_eq!(
        by_status,
        ["CR-1", "CR-2.1", "CR-2.2"],
        "a listing by status tells them apart too"
    );
    let by_status_filter = ReviewFilter {
        statuses: vec![status],
        ..ReviewFilter::default()
    };
    let listed: Vec<ReviewOutline> = here
        .list(&by_status_filter)
        .unwrap()
        .iter()
        .map(ReviewOutline::of)
        .collect();
    assert_eq!(
        here.outlines(&by_status_filter).unwrap(),
        listed,
        "their outlines tell them apart as the listing does"
    );
    let clash = here.review(&ReviewRef::numbered(2)).unwrap_err();
    assert!(matches!(clash, Error::Invalid(_)), "{clash}");
    assert!(here.review(&ReviewRef("CR-2.1".into())).is_ok());
}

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
