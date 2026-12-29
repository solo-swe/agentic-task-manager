use std::sync::{Arc, Mutex};

use crate::code_review::{CodeReview, CommentKind, Increment, ReviewModel};
use crate::memory::MemoryStore;
use crate::model::{Actor, Anchor, ReviewHeader, RoundKind, Status};
use crate::records::{change_data, keep_opened, round_content, start_chain};
use crate::store::{ChainRevision, ReviewFilter, ReviewStore, RoundRevision};
use crate::store_contract as contract;
use crate::test_support::{opened, served, stored_round};

fn boxed() -> Box<dyn ReviewStore> {
    Box::new(MemoryStore::new())
}

fn shared() -> Arc<Mutex<MemoryStore>> {
    Arc::new(Mutex::new(MemoryStore::new()))
}

fn round(base: Option<&str>) -> Increment {
    stored_round(base, "diff", &Actor::from("claude:A"))
}

fn create(store: &mut dyn ReviewStore, title: &str) -> ReviewHeader {
    let by = Actor::from("claude:A");
    let review = opened(title, Status::Waiting, &[], Some(&by), None);
    keep_opened(store, review, &round(None)).unwrap()
}

fn close(store: &mut dyn ReviewStore, header: &ReviewHeader) {
    let review = store.review(&header.reference).unwrap();
    change_data(store, &review, |data| data.status = Status::Closed).unwrap();
}

#[test]
fn a_revision_of_what_the_review_doesnt_hold_is_refused() {
    let mut store = MemoryStore::new();
    let header = create(&mut store, "One");
    let review = store.review(&header.reference).unwrap();
    let missing = crate::model::CommentId("c9".into());
    assert!(ChainRevision::of(&review, missing).is_err());
    let last = RoundRevision::of_last(&review).unwrap();
    assert_eq!(last.round.content.number.get(), 1);
    let ReviewModel::Code(code) = &review else {
        panic!("a code review");
    };
    let roundless = CodeReview::starting_at(
        code.identity().clone(),
        code.data.clone(),
        Vec::new(),
        code.baseline().boxed(),
    );
    assert!(RoundRevision::of_last(&ReviewModel::Code(roundless)).is_err());
}

#[test]
fn a_boxed_store_keeps_the_contract() {
    contract::an_empty_store_lists_and_finds_nothing(&mut boxed());
    contract::a_new_review_is_kept_numbered_with_its_first_round(&mut boxed());
    contract::a_new_live_review_is_kept_with_its_baseline_and_no_round(&mut boxed());
    contract::a_review_is_read_in_the_model_by_its_reference_or_id(&mut boxed());
    contract::the_statuses_are_those_of_the_reviews_named(&mut boxed());
    contract::reviews_are_listed_newest_first_and_filtered(&mut boxed());
    contract::a_new_review_with_rounds_or_chains_is_refused(&mut boxed());
    contract::what_it_keeps_is_stamped_by_the_store(&mut boxed());
    contract::a_taken_id_is_the_next_free_one(&mut boxed());
    contract::a_reviews_header_and_rounds_are_changed_as_asked(&mut boxed());
    contract::comments_are_kept_replied_to_edited_and_resolved(&mut boxed());
    contract::a_draft_is_a_comment_kept_unserved_until_published(&mut boxed());
    contract::writes_answer_with_what_they_changed_and_the_version(&mut boxed());
    contract::every_method_on_a_review_it_hasnt_is_not_found(&mut boxed());
    contract::rewrites_are_recorded_once_by_name_and_listed_by_it(&mut boxed());
    contract::the_outlines_are_those_of_the_reviews_listed(&mut boxed());
}

#[cfg(feature = "mock")]
#[test]
fn a_held_store_asks_its_store_for_outlines_never_for_whole_reviews() {
    let filter = ReviewFilter {
        statuses: vec![Status::Waiting],
        ..ReviewFilter::default()
    };
    let held = || {
        let mut store = crate::store::MockReviewStore::new();
        let asked = filter.clone();
        store
            .expect_outlines()
            .withf(move |given| *given == asked)
            .times(1)
            .returning(|_| Ok(Vec::new()));
        store.expect_list().never();
        store
    };
    let boxed: Box<crate::store::MockReviewStore> = Box::new(held());
    assert_eq!(boxed.outlines(&filter).unwrap(), Vec::new());
    let shared = Arc::new(Mutex::new(held()));
    assert_eq!(shared.outlines(&filter).unwrap(), Vec::new());
}

#[test]
fn a_shared_store_keeps_the_contract() {
    contract::an_empty_store_lists_and_finds_nothing(&mut shared());
    contract::a_new_review_is_kept_numbered_with_its_first_round(&mut shared());
    contract::a_new_live_review_is_kept_with_its_baseline_and_no_round(&mut shared());
    contract::a_review_is_read_in_the_model_by_its_reference_or_id(&mut shared());
    contract::the_statuses_are_those_of_the_reviews_named(&mut shared());
    contract::reviews_are_listed_newest_first_and_filtered(&mut shared());
    contract::a_new_review_with_rounds_or_chains_is_refused(&mut shared());
    contract::what_it_keeps_is_stamped_by_the_store(&mut shared());
    contract::a_taken_id_is_the_next_free_one(&mut shared());
    contract::a_reviews_header_and_rounds_are_changed_as_asked(&mut shared());
    contract::comments_are_kept_replied_to_edited_and_resolved(&mut shared());
    contract::a_draft_is_a_comment_kept_unserved_until_published(&mut shared());
    contract::writes_answer_with_what_they_changed_and_the_version(&mut shared());
    contract::every_method_on_a_review_it_hasnt_is_not_found(&mut shared());
    contract::rewrites_are_recorded_once_by_name_and_listed_by_it(&mut shared());
    contract::the_outlines_are_those_of_the_reviews_listed(&mut shared());
}

#[test]
fn a_shared_stores_holders_see_one_anothers_writes() {
    let mut one = shared();
    let other = Arc::clone(&one);
    let header = create(&mut one, "One");
    assert_eq!(
        served(&other, &header.reference).unwrap().header.title,
        "One"
    );
    let told = Arc::new(Mutex::new(0));
    let count = Arc::clone(&told);
    let _watch = other
        .subscribe(Arc::new(move || *count.lock().unwrap() += 1))
        .unwrap();
    close(&mut one, &header);
    assert_eq!(*told.lock().unwrap(), 1);
}

#[test]
fn a_shared_store_whose_holder_panicked_is_still_the_store() {
    let store = shared();
    let held = Arc::clone(&store);
    let _ = std::thread::spawn(move || {
        let _guard = held.lock().unwrap();
        panic!("a holder failing while it holds the lock");
    })
    .join();
    assert!(store.is_poisoned());
    assert_eq!(store.list(&ReviewFilter::default()).unwrap(), Vec::new());
}

#[test]
fn every_review_whole_and_no_problems_by_default() {
    let mut store = boxed();
    let (a, b) = (create(&mut *store, "A"), create(&mut *store, "B"));
    let review = store.review(&a.reference).unwrap();
    start_chain(
        &mut *store,
        &review,
        &Anchor::default(),
        CommentKind::Remark,
        "Fine.",
        &Actor::from("Hakan"),
    )
    .unwrap();
    let all = store.list(&ReviewFilter::default()).unwrap();
    let titles: Vec<&str> = all.iter().map(|r| r.data().title.as_str()).collect();
    assert_eq!(titles, ["B", "A"], "newest first, as listed");
    assert_eq!(all[1].chains().len(), 1, "whole: with its comments");
    assert_eq!(store.problems().unwrap(), Vec::<String>::new());
    assert_eq!(all[0].identity().id, b.id);
    assert_eq!(
        store.reach(),
        crate::ReviewReach::WorkingCopy,
        "this copy's"
    );
    assert_eq!(shared().reach(), crate::ReviewReach::WorkingCopy);
}

#[test]
fn a_reviews_rounds_are_read_in_order_and_another_stores_review_isnt_found() {
    let mut store = boxed();
    let header = create(&mut *store, "A");
    let ReviewModel::Code(code) = store.review(&header.reference).unwrap() else {
        panic!("a code review");
    };
    let next = round_content(
        &code,
        &round(Some("1111111111111111111111111111111111111111")),
    )
    .unwrap();
    store.add_round(&header.id, next).unwrap();
    let rounds = served(&*store, &header.reference).unwrap().rounds;
    assert_eq!(
        rounds
            .iter()
            .map(|r| (r.number, &r.kind))
            .collect::<Vec<_>>(),
        [
            (1, &RoundKind::Files),
            (
                2,
                &RoundKind::Working {
                    base: "1111111111111111111111111111111111111111".into()
                }
            )
        ]
    );
    let mut elsewhere = boxed();
    let theirs = create(&mut *elsewhere, "Theirs");
    let mut mine = boxed();
    create(&mut *mine, "Mine");
    assert!(
        mine.review(&crate::model::ReviewRef(theirs.id.0.clone()))
            .is_err(),
        "another store's review"
    );
}

#[test]
fn a_memory_stores_revision_moves_with_each_write_and_only_then() {
    use atm_common::Revision;
    let mut store = MemoryStore::new();
    assert_eq!(store.revision(), Revision::counted(0));
    let header = create(&mut store, "A");
    let created = store.revision();
    assert_eq!(created, Revision::counted(1));
    store.review(&header.reference).unwrap();
    assert_eq!(store.revision(), created, "a read changes nothing");
    close(&mut store, &header);
    assert_eq!(store.revision(), Revision::counted(2));
    let data = store.review(&header.reference).unwrap().data().clone();
    assert!(
        store
            .set_data(&crate::model::ReviewId("gone".into()), data)
            .is_err()
    );
    assert_eq!(store.revision(), Revision::counted(2));
    let listed = store.listed(&ReviewFilter::default()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].branch, None);
    let review = store.review(&header.reference).unwrap();
    assert_eq!(store.added_in(review.identity()), None);
    let commit = atm_common::ObjectId::parse(&"a1".repeat(20)).unwrap();
    let history = atm_vcs::fake::FakeRepository::default().handle();
    assert_eq!(
        store.as_committed(&history, &review, &commit, &commit),
        None
    );
}
