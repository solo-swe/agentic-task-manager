//! Each step of a task's life as it is written on the task: the fields it sets and takes away, in the file's order,
//! and nothing for a step with nothing to record.

use serde_json::{Value, json};

use crate::Task;
use crate::coordination::WaitingEntry;

fn task(stored: Value) -> Task {
    Task::from_value(stored).expect("a task")
}

const AT: &str = "2026-05-01T08:00:00Z";
const EARLIER: &str = "2026-05-01T07:00:00Z";

fn stored(task: &Task) -> String {
    serde_json::to_string(task).unwrap()
}

#[test]
fn a_status_is_set_in_its_place() {
    let mut t = task(json!({"id": "T-1", "status": "todo", "name": "N"}));
    t.set_status("in_progress");
    assert_eq!(
        stored(&t),
        r#"{"id":"T-1","status":"in_progress","name":"N"}"#
    );
}

#[test]
fn a_block_is_recorded_and_kept_when_it_ends() {
    let mut t = task(json!({"id": "T-1"}));
    t.block(Some("user"), &["Which?".into()], EARLIER);
    assert_eq!(
        t.to_value(),
        json!({"id": "T-1", "waiting_on": "user", "questions": ["Which?"], "blocked_at": EARLIER})
    );
    t.end_block(AT);
    assert_eq!(
        t.to_value()["blocks"],
        json!([{"from": EARLIER, "to": AT, "on": "user"}])
    );
    // Waiting on nobody named: no `on`; a task that records no block: nothing
    let mut unnamed = task(json!({}));
    unnamed.block(None, &[], EARLIER);
    assert_eq!(unnamed.to_value()["waiting_on"], Value::Null);
    unnamed.end_block(AT);
    assert_eq!(
        unnamed.to_value()["blocks"],
        json!([{"from": EARLIER, "to": AT}])
    );
    let mut never = task(json!({"blocked_at": ""}));
    never.end_block(AT);
    assert_eq!(never.to_value(), json!({"blocked_at": ""}));
}

#[test]
fn a_review_round_is_kept_with_its_decision_when_it_ends() {
    const DECISIONS: [&str; 3] = ["approved", "changes_requested", "rejected"];
    let mut t = task(json!({}));
    t.request_review(EARLIER);
    assert_eq!(
        t.to_value(),
        json!({"review_requested_at": EARLIER, "review_state": "waiting"})
    );
    // Never decided: it ends now, with no outcome
    let mut undecided = t.clone();
    undecided.end_review_round(AT, &DECISIONS);
    assert_eq!(
        undecided.to_value()["reviews"],
        json!([{"from": EARLIER, "to": AT}])
    );
    // Decided: it ended when it was decided, with the decision
    t.decide_review(Some("approved"), "2026-05-01T07:30:00Z");
    t.end_review_round(AT, &DECISIONS);
    assert_eq!(
        t.to_value()["reviews"],
        json!([{"from": EARLIER, "to": "2026-05-01T07:30:00Z", "outcome": "approved"}])
    );
    t.forget_review_decision();
    assert_eq!(t.review_state(), None);
    assert_eq!(t.reviewed_at(), None);
    let mut never = task(json!({"id": "T-1"}));
    never.end_review_round(AT, &DECISIONS);
    assert_eq!(never.to_value(), json!({"id": "T-1"}));
}

#[test]
fn a_skip_ends_the_wait_and_says_why_when_it_isnt_the_default() {
    let mut t =
        task(json!({"id": "T-1", "waiting_on": "user", "questions": ["Q"], "blocked_at": EARLIER}));
    t.skip(AT, None, None);
    assert_eq!(t.to_value(), json!({"id": "T-1", "skipped_at": AT}));
    let mut duplicate = task(json!({}));
    duplicate.skip(AT, Some("duplicate"), Some("T-9"));
    assert_eq!(
        stored(&duplicate),
        format!(r#"{{"skipped_at":"{AT}","resolution":"duplicate","duplicate_of":"T-9"}}"#)
    );
}

#[test]
fn a_start_begins_a_new_round_of_work() {
    let mut t = task(json!({
        "id": "T-1", "review_requested_at": EARLIER, "completed_at": EARLIER, "completed_by": "a", "agent": "old"
    }));
    t.start(AT, Some("bob"));
    assert_eq!(
        t.to_value(),
        json!({"id": "T-1", "started_at": AT, "started_by": "bob"})
    );
    let mut unnamed = task(json!({}));
    unnamed.start(AT, None);
    assert_eq!(unnamed.to_value(), json!({"started_at": AT}));
}

#[test]
fn a_completion_records_who_and_the_commit_when_given() {
    let mut t = task(json!({}));
    t.complete(AT, Some("bob"), Some("abc"));
    assert_eq!(
        stored(&t),
        format!(r#"{{"completed_at":"{AT}","completed_by":"bob","commit":"abc"}}"#)
    );
    let mut bare = task(json!({}));
    bare.complete(AT, None, None);
    assert_eq!(bare.to_value(), json!({"completed_at": AT}));
}

#[test]
fn a_commit_recorded_replaces_the_one_before() {
    let mut t = task(json!({"id": "T-1", "commit": "abc"}));
    t.record_commit("def");
    assert_eq!(stored(&t), r#"{"id":"T-1","commit":"def"}"#);
    let mut first = task(json!({}));
    first.record_commit("abc");
    assert_eq!(first.commit(), Some("abc"));
}

#[test]
fn a_pull_request_recorded_is_open_until_its_merge_is() {
    let mut t = task(json!({"pr": {"number": 3, "url": "https://x/3"}, "merged_at": EARLIER}));
    t.record_pull_request(7, "https://x/7");
    assert_eq!(
        t.to_value(),
        json!({"pr": {"number": 7, "url": "https://x/7"}}),
        "a merge recorded before is forgotten: it was another pull request's"
    );
    assert!(t.in_open_pull_request());
    t.record_merge(AT);
    assert_eq!((t.is_merged(), t.merged_at()), (true, Some(AT)));
}

#[test]
fn a_code_review_is_linked_once_and_unlinked_by_its_id() {
    let first = json!({"id": "r1", "ref": "CR-1"});
    let second = json!({"id": "r2", "ref": "CR-2"});
    let mut t = task(json!({"id": "T-1"}));
    t.link_code_review(&first, true);
    t.link_code_review(&second, true);
    // Linked again under another reference: the link is replaced, last
    let renamed = json!({"id": "r1", "ref": "CR-9"});
    t.link_code_review(&renamed, true);
    assert_eq!(t.to_value()["code_reviews"], json!([second, renamed]));
    t.link_code_review(&first, false);
    assert_eq!(t.to_value()["code_reviews"], json!([second]));
    // One it doesn't name: nothing changes; the last one gone: it names none
    t.link_code_review(&json!({"id": "r7"}), false);
    assert_eq!(t.to_value()["code_reviews"], json!([second]));
    t.link_code_review(&second, false);
    assert_eq!(t.to_value(), json!({"id": "T-1"}));
    // A field that holds something else is replaced by the links
    let mut odd = task(json!({"code_reviews": "CR-1"}));
    odd.link_code_review(&first, true);
    assert_eq!(odd.to_value()["code_reviews"], json!([first]));
}

#[test]
fn an_inbox_item_it_came_from_is_named_once() {
    let mut t = task(json!({}));
    t.record_source("IN-3");
    t.record_source("IN-4");
    t.record_source("IN-3");
    assert_eq!(t.to_value(), json!({"from": ["IN-3", "IN-4"]}));
    let mut odd = task(json!({"from": "IN-1"}));
    odd.record_source("IN-3");
    assert_eq!(odd.to_value(), json!({"from": ["IN-3"]}));
}

#[test]
fn the_sprint_review_is_awaited_then_passed() {
    let mut t = task(json!({}));
    t.await_sprint_review();
    assert!(t.awaits_sprint_review());
    t.pass_sprint_review();
    assert!(!t.awaits_sprint_review());
    assert_eq!(t.to_value(), json!({"sprint_review": "reviewed"}));
}

#[test]
fn a_task_waits_as_another_working_copy_recorded_it() {
    let record = WaitingEntry::from_value(
        &json!({"status": "blocked", "waiting_on": "user", "questions": ["Q"], "review_state": ""}),
    );
    let mut t = task(json!({"id": "T-1", "status": "todo"}));
    t.wait_as(&record);
    assert_eq!(
        t.to_value(),
        json!({"id": "T-1", "status": "blocked", "waiting_on": "user", "questions": ["Q"]}),
        "what the record leaves empty isn't taken"
    );
    let in_review = WaitingEntry::from_value(
        &json!({"status": "in_review", "waiting_on": "", "questions": [], "review_state": "pending"}),
    );
    let mut reviewed = task(json!({"id": "T-2"}));
    reviewed.wait_as(&in_review);
    assert_eq!(
        reviewed.to_value(),
        json!({"id": "T-2", "status": "in_review", "review_state": "pending"})
    );
    let mut bare = task(json!({}));
    bare.wait_as(&WaitingEntry::default());
    assert_eq!(bare.to_value(), json!({"status": null}));
}
