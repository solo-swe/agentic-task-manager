use std::sync::{Arc, Mutex};

use atm_review::code_review::ReviewModel;
use atm_review::code_review::{CodeVersion, Increment};
use atm_review::memory::MemoryStore as Reviews;
use atm_review::records::{baseline_at, keep_opened, new_code_review, review_data};
use atm_review::{Actor, ReviewStore, Status};
use atm_vcs::{MockVersionControl, Vcs};
use serde_json::{Value, json};

use super::task_of;
use crate::project::Project;
use crate::reviews::test_support::{at_commit, stored};
use crate::runtime::MemoryRuntime;

const KEPT: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const MOVED: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
const HEAD: &str = "2222222222222222222222222222222222222222";
const BLOB: &str = "3333333333333333333333333333333333333333";

fn object(id: &str) -> atm_common::ObjectId {
    atm_common::ObjectId::parse(id).unwrap()
}

fn task(id: &str, number: u64, aliases: &[&str]) -> Value {
    json!({"id": id, "number": number, "aliases": aliases, "name": id, "type": "feature", "status": "todo"})
}

fn keyed() -> atm_db::MemoryStore {
    let meta = json!({"format": 2, "key": "ATM", "next_number": 14});
    let tasks = [task(KEPT, 12, &[]), task(MOVED, 13, &["ATM-12"])]
        .into_iter()
        .map(|t| serde_json::from_value::<atm_common::Task>(t.clone()).unwrap())
        .collect();
    atm_db::MemoryStore::new(tasks, Vec::new(), meta.as_object().unwrap()).unwrap()
}

fn keyed_project() -> Project {
    MemoryRuntime::of(keyed()).open("p1")
}

fn keyed_on(vcs: Vcs) -> Project {
    MemoryRuntime::of(keyed()).with_vcs("p1", vcs).open("p1")
}

fn read_by_name_on(vcs: Vcs) -> Project {
    MemoryRuntime::of(keyed().reading_lazily())
        .with_vcs("p1", vcs)
        .open("p1")
}

#[test]
fn on_a_store_read_by_name_the_key_and_its_holders_are_found_by_query_as_in_the_record() {
    let (store, review) = reviews(range());
    let handle = |key: &str| atm_common::TaskHandle::parse(key).unwrap();
    for (key, holder_then, meant) in [
        ("ATM-12", MOVED, MOVED),
        ("ATM-12", KEPT, KEPT),
        ("atm-12", MOVED, MOVED),
        ("ATM-13", KEPT, MOVED),
        (MOVED, KEPT, MOVED),
    ] {
        let p = read_by_name_on(history(holder_then));
        assert_eq!(
            task_of(&p, Some(&store), &review, &handle(key)).unwrap(),
            meant,
            "{key}, held by {holder_then} then"
        );
    }
}

fn history(holder: &str) -> Vcs {
    let then = json!({"meta": {"format": 2, "key": "ATM"}, "tasks": [task(holder, 12, &[])]});
    let mut git = MockVersionControl::new();
    git.expect_blob_in().returning(|commit, path| {
        (commit.as_str() == HEAD && path == ".agentic-task-manager/tasks.json")
            .then(|| (1, object(BLOB)))
    });
    git.expect_blob_bytes().returning(move |blob| {
        Ok(if blob.as_str() == BLOB {
            then.to_string().into_bytes()
        } else {
            Vec::new()
        })
    });
    Vcs::new(Arc::new(git))
}

fn new_review(
    version: Box<dyn CodeVersion>,
    submodule: Option<&str>,
) -> (atm_review::code_review::CodeReview, Increment) {
    let baseline = if version.commit().is_some() {
        Some(object(&"1".repeat(40)))
    } else {
        version.history_point().map(|c| c.object().clone())
    };
    let data = review_data(
        "T",
        "",
        Status::Waiting,
        Some(Actor::from("claude:1")),
        Vec::new(),
    );
    let tasks = vec![atm_common::TaskHandle::parse("ATM-12").unwrap()];
    let review = new_code_review(data, tasks, baseline_at(baseline.as_ref()));
    let first = Increment {
        version,
        submodule: submodule.map(|s| atm_common::ProjectPath::parse(s).unwrap()),
        note: atm_review::code_review::Markdown::new(""),
        by: Actor::from("claude:1"),
    };
    (review, first)
}

fn reviews(version: Box<dyn CodeVersion>) -> (Arc<Mutex<Reviews>>, ReviewModel) {
    let mut store = Reviews::new();
    let (review, first) = new_review(version, None);
    let header = keep_opened(&mut store, review, &first).unwrap();
    let review = store.review(&header.reference).unwrap();
    (Arc::new(Mutex::new(store)), review)
}

fn review_of(version: Box<dyn CodeVersion>, submodule: Option<&str>) -> ReviewModel {
    let mut memory = Reviews::new();
    let (review, first) = new_review(version, submodule);
    let header = keep_opened(&mut memory, review, &first).unwrap();
    memory.review(&header.reference).unwrap()
}

fn range() -> Box<dyn CodeVersion> {
    at_commit(&object(HEAD))
}

fn files() -> Box<dyn CodeVersion> {
    stored(None, "")
}

fn change_on_head() -> Box<dyn CodeVersion> {
    stored(Some(&object(HEAD)), "")
}

#[test]
fn without_a_review_store_a_key_means_what_it_means_to_every_command() {
    let (_, review) = reviews(range());
    assert_eq!(
        task_of(
            &keyed_project(),
            None,
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn an_ambiguous_key_means_the_task_that_held_it_when_the_review_was_made() {
    let (store, review) = reviews(range());
    let p = keyed_on(history(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
    let p = keyed_on(history(KEPT));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_working_rounds_base_is_its_commit_too() {
    let (store, review) = reviews(change_on_head());
    let p = keyed_on(history(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
}

#[test]
fn with_no_history_to_read_the_key_means_what_it_means_now() {
    let (store, review) = reviews(files());
    let p = keyed_on(history(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
    let (store, review) = reviews(range());
    assert_eq!(
        task_of(
            &keyed_project(),
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
    let p = keyed_on(history("0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099"));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_key_no_other_task_answers_to_reads_no_history() {
    let (store, review) = reviews(range());
    let p = keyed_on(Vcs::new(Arc::new(MockVersionControl::new())));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-13").unwrap()
        )
        .unwrap(),
        MOVED
    );
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse(MOVED).unwrap()
        )
        .unwrap(),
        MOVED,
        "a UUID names one task"
    );
    assert!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-99").unwrap()
        )
        .is_err()
    );
}

fn mock_reviews(added: Option<&str>) -> atm_review::MockReviewStore {
    let mut store = atm_review::MockReviewStore::new();
    store.expect_added_in().return_const(added.map(object));
    store
}

fn history_adding_review(holder: &str) -> Vcs {
    let then = json!({"meta": {"format": 2, "key": "ATM"}, "tasks": [task(holder, 12, &[])]});
    let mut git = MockVersionControl::new();
    git.expect_blob_in()
        .returning(|commit, _| (commit.as_str() == HEAD).then(|| (1, object(BLOB))));
    git.expect_blob_bytes()
        .returning(move |_| Ok(then.to_string().into_bytes()));
    Vcs::new(Arc::new(git))
}

#[test]
fn a_review_without_a_rounds_commit_is_read_at_the_commit_that_added_its_file() {
    let review = review_of(files(), None);
    let store = mock_reviews(Some(HEAD));
    let p = keyed_on(history_adding_review(MOVED));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
    let store = mock_reviews(None);
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_picked_commits_round_is_read_at_the_commit_it_was_taken_on_and_a_submodules_round_not_at_all()
{
    let p = keyed_on(history(MOVED));
    let store = mock_reviews(None);
    let review = review_of(change_on_head(), None);
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        MOVED
    );
    let review = review_of(change_on_head(), Some("lib"));
    assert_eq!(
        task_of(
            &p,
            Some(&store),
            &review,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        KEPT
    );
}

#[test]
fn a_tasks_file_at_the_commit_that_isnt_task_data_tells_nothing() {
    let (store, review) = reviews(range());
    for bytes in [b"not json".to_vec(), br#"{"tasks": []}"#.to_vec()] {
        let mut git = MockVersionControl::new();
        git.expect_blob_in()
            .returning(|_, _| Some((1, object(BLOB))));
        git.expect_blob_bytes()
            .returning(move |_| Ok(bytes.clone()));
        let p = keyed_on(Vcs::new(Arc::new(git)));
        assert_eq!(
            task_of(
                &p,
                Some(&store),
                &review,
                &atm_common::TaskHandle::parse("ATM-12").unwrap()
            )
            .unwrap(),
            KEPT
        );
    }
}
