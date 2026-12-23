//! Each step of a task's life as it is written on the task: the fields it sets and takes away, in the file's order,
//! and nothing for a step with nothing to record.

use serde_json::{Value, json};

use crate::coordination::WaitingEntry;
use crate::review::{ReviewId, ReviewRef};
use crate::task::{CodeReviewLink, Heartbeat, HeartbeatSource, MAX_NOTE, Question};
use crate::{
    Actor, BlockedOn, CommitSha, Instant, Outcome, ProjectReference, ReviewState, Source, Task,
    TaskReference, TaskResolution, Vocabulary,
};

fn sha(text: &str) -> CommitSha {
    CommitSha::parse(text).unwrap()
}

fn task(stored: Value) -> Task {
    serde_json::from_value(stored).expect("a task")
}

fn waiting(stored: Value) -> WaitingEntry {
    serde_json::from_value(stored).expect("a waiting entry")
}

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

const AT: &str = "2026-05-01T08:00:00Z";
const EARLIER: &str = "2026-05-01T07:00:00Z";
const LATER: &str = "2026-05-01T09:00:00Z";

fn stored(task: &Task) -> String {
    serde_json::to_string(task).unwrap()
}

#[test]
fn a_status_is_set_in_its_place() {
    let mut t = task(json!({"id": "T-1", "status": "todo", "name": "N"}));
    t.set_status(&crate::StatusId::parse("in_progress").unwrap());
    assert_eq!(
        stored(&t),
        r#"{"id":"T-1","status":"in_progress","name":"N"}"#
    );
}

#[test]
fn a_block_is_recorded_and_kept_when_it_ends() {
    let mut t = task(json!({"id": "T-1"}));
    t.block(
        BlockedOn::User,
        &[Question::try_from("Which?").unwrap()],
        at(EARLIER),
    );
    assert_eq!(
        json!(t),
        json!({"id": "T-1", "waiting_on": "user", "questions": ["Which?"], "blocked_at": EARLIER})
    );
    t.end_block(at(AT));
    assert_eq!(
        json!(t)["blocks"],
        json!([{"from": EARLIER, "to": AT, "on": "user"}])
    );
    // Waiting on nobody it names (none, or a word that isn't one): no `on`; a task that records no block: nothing
    for stored in [
        json!({"blocked_at": EARLIER}),
        json!({"waiting_on": "nobody", "blocked_at": EARLIER}),
    ] {
        let mut unnamed = task(stored.clone());
        unnamed.end_block(at(AT));
        assert_eq!(
            json!(unnamed)["blocks"],
            json!([{"from": EARLIER, "to": AT}]),
            "{stored}"
        );
    }
    let mut never = task(json!({"blocked_at": ""}));
    never.end_block(at(AT));
    assert_eq!(json!(never), json!({"blocked_at": ""}));
}

#[test]
fn a_review_round_is_kept_with_its_decision_when_it_ends() {
    let mut t = task(json!({}));
    t.request_review(at(EARLIER));
    assert_eq!(
        json!(t),
        json!({"review_requested_at": EARLIER, "review_state": "waiting"})
    );
    // Never decided: it ends now, with no outcome
    let mut undecided = t.clone();
    undecided.end_review_round(at(AT));
    assert_eq!(
        json!(undecided)["reviews"],
        json!([{"from": EARLIER, "to": AT}])
    );
    // Decided: it ended when it was decided, with the decision
    t.decide_review(ReviewState::Approved, at("2026-05-01T07:30:00Z"));
    t.end_review_round(at(AT));
    assert_eq!(
        json!(t)["reviews"],
        json!([{"from": EARLIER, "to": "2026-05-01T07:30:00Z", "outcome": "approved"}])
    );
    t.forget_review_decision();
    assert_eq!(t.review_state(), None);
    assert_eq!(t.reviewed_at(), None);
    let mut never = task(json!({"id": "T-1"}));
    never.end_review_round(at(AT));
    assert_eq!(json!(never), json!({"id": "T-1"}));
}

#[test]
fn a_skip_ends_the_wait_and_says_why_when_it_isnt_the_default() {
    let mut t =
        task(json!({"id": "T-1", "waiting_on": "user", "questions": ["Q"], "blocked_at": EARLIER}));
    t.skip(at(AT), None, None);
    assert_eq!(json!(t), json!({"id": "T-1", "skipped_at": AT}));
    let mut duplicate = task(json!({}));
    duplicate.skip(
        at(AT),
        Some(TaskResolution::Duplicate),
        Some(&TaskReference::parse("T-9").unwrap()),
    );
    assert_eq!(
        stored(&duplicate),
        format!(r#"{{"skipped_at":"{AT}","resolution":"duplicate","duplicate_of":"T-9"}}"#)
    );
}

/// ATM-1085: finished, skipped or back to do, no one works on it: its worker and heartbeat go; its owner stays
#[test]
fn a_finish_lets_its_worker_go() {
    let vocab = Vocabulary::default();
    let started = || {
        let mut t = task(
            json!({"id": "T-1", "status": "in_progress", "owner": {"who": "ann", "since": EARLIER}}),
        );
        t.start(at(AT), Some(&Actor::named("claude:1")));
        t.beat(Heartbeat::new(at(LATER), HeartbeatSource::Watch));
        t
    };
    let mut done = started();
    done.complete(at(LATER), None, None);
    let mut skipped = started();
    skipped.skip(at(LATER), None, None);
    let mut back = started();
    back.back_to_todo(&vocab, None, at(LATER), false);
    for t in [done, skipped, back] {
        assert_eq!((t.worker(), t.heartbeat()), (None, None), "{}", json!(t));
        assert!(t.owner().is_some());
    }
    let mut beating = started();
    assert_eq!(
        beating.heartbeat().map(Heartbeat::from),
        Some(HeartbeatSource::Watch)
    );
    beating.forget_heartbeat();
    assert_eq!(beating.heartbeat(), None);
    assert!(beating.worker().is_some());
}

#[test]
fn a_start_begins_a_new_round_of_work() {
    let mut t = task(json!({
        "id": "T-1", "review_requested_at": EARLIER, "completed_at": EARLIER, "completed_by": "a", "agent": "old"
    }));
    t.start(at(AT), Some(&Actor::named("claude:1")));
    assert_eq!(
        json!(t),
        json!({
            "id": "T-1", "started_at": AT, "started_by": "claude:1",
            "worker": {"who": "claude:1", "since": AT}
        })
    );
    // Whoever starts it takes it over, from then, the last worker's heartbeat gone (ATM-1085)
    t.beat(Heartbeat::new(at(AT), HeartbeatSource::Watch));
    t.start(at(LATER), Some(&Actor::named("bob")));
    let worker = t.worker().unwrap();
    assert_eq!(
        (worker.who().to_string(), worker.since()),
        ("bob".into(), at(LATER))
    );
    assert_eq!(t.heartbeat(), None);
    for no_one in [None, Some(Actor::named(""))] {
        let mut unnamed = task(json!({}));
        unnamed.start(at(AT), no_one.as_ref());
        assert_eq!(json!(unnamed), json!({"started_at": AT}));
    }
}

#[test]
fn a_completion_records_who_and_the_commit_when_given() {
    let mut t = task(json!({}));
    t.complete(at(AT), Some(&Actor::named("bob")), Some(&sha("abc")));
    assert_eq!(
        stored(&t),
        format!(r#"{{"completed_at":"{AT}","completed_by":"bob","commit":"abc"}}"#)
    );
    for no_one in [None, Some(Actor::named(""))] {
        let mut bare = task(json!({}));
        bare.complete(at(AT), no_one.as_ref(), None);
        assert_eq!(json!(bare), json!({"completed_at": AT}));
    }
}

/// ATM-900: the person at start and at done, each replacing the one before; a new start takes the done's away, and
/// going back to to do both; one that isn't an object reads as none
#[test]
fn the_person_at_start_and_done_is_recorded_and_goes_with_the_attempt() {
    let ana = crate::Person::of("Ana", Some("ana@example.com")).unwrap();
    let bob = crate::Person::of("Bob", None).unwrap();
    let mut t = task(json!({"id": "T-1", "status": "todo"}));
    t.record_person_at_start(&bob);
    t.record_person_at_start(&ana);
    t.record_person_at_done(&bob);
    assert_eq!(t.started_by_person(), Some(&ana));
    assert_eq!(t.completed_by_person(), Some(&bob));
    assert_eq!(
        stored(&t),
        r#"{"id":"T-1","status":"todo","started_by_person":{"name":"Ana","email":"ana@example.com"},"completed_by_person":{"name":"Bob"}}"#
    );
    let mut again = t.clone();
    again.start(at(AT), None);
    assert_eq!(again.started_by_person(), Some(&ana));
    assert_eq!(again.completed_by_person(), None);
    t.back_to_todo(&Vocabulary::default(), None, at(AT), true);
    assert_eq!(t.started_by_person(), None);
    assert_eq!(t.completed_by_person(), None);
    let odd = task(json!({"started_by_person": "Ana", "completed_by_person": {"email": 1}}));
    assert_eq!(odd.started_by_person(), None);
    assert_eq!(odd.completed_by_person(), None);
    assert_eq!(
        stored(&odd),
        r#"{"started_by_person":"Ana","completed_by_person":{"email":1}}"#,
        "kept as the file has them"
    );
}

#[test]
fn a_commit_recorded_replaces_the_one_before() {
    let mut t = task(json!({"id": "T-1", "commit": "abc"}));
    t.record_commit(&sha("def"));
    assert_eq!(stored(&t), r#"{"id":"T-1","commit":"def"}"#);
    let mut first = task(json!({}));
    first.record_commit(&sha("abc"));
    assert_eq!(first.commit(), Some(&sha("abc")));
}

#[test]
fn a_pull_request_recorded_is_open_until_its_merge_is() {
    let mut t = task(json!({"pr": {"number": 3, "url": "https://x/3"}, "merged_at": EARLIER}));
    t.record_pull_request(7, "https://x/7");
    assert_eq!(
        json!(t),
        json!({"pr": {"number": 7, "url": "https://x/7"}}),
        "a merge recorded before is forgotten: it was another pull request's"
    );
    assert!(t.in_open_pull_request());
    t.record_merge(at(AT));
    assert_eq!((t.is_merged(), t.merged_at()), (true, Some(at(AT))));
}

#[test]
fn a_code_review_is_linked_once_and_unlinked_by_its_id() {
    let link = |id: &str, reference: &str| {
        CodeReviewLink::new(&ReviewId(id.into()), &ReviewRef(reference.into()))
    };
    let (first, second) = (link("r1", "CR-1"), link("r2", "CR-2"));
    let stored = |link: &CodeReviewLink| serde_json::to_value(link).unwrap();
    let mut t = task(json!({"id": "T-1"}));
    t.link_code_review(&first, true);
    t.link_code_review(&second, true);
    // Linked again under another reference: the link is replaced, last
    let renamed = link("r1", "CR-9");
    t.link_code_review(&renamed, true);
    assert_eq!(
        json!(t)["code_reviews"],
        json!([{"id": "r2", "ref": "CR-2"}, {"id": "r1", "ref": "CR-9"}])
    );
    t.link_code_review(&first, false);
    assert_eq!(json!(t)["code_reviews"], json!([stored(&second)]));
    // One it doesn't name: nothing changes; the last one gone: it names none
    t.link_code_review(&link("r7", "CR-7"), false);
    assert_eq!(json!(t)["code_reviews"], json!([stored(&second)]));
    assert_eq!(
        t.code_reviews()
            .map(|l| (l.id(), l.reference()))
            .collect::<Vec<_>>(),
        [(
            Some(&ReviewId("r2".into())),
            Some(&ReviewRef("CR-2".into()))
        )]
    );
    t.link_code_review(&second, false);
    assert_eq!(json!(t), json!({"id": "T-1"}));
    // A field that holds something else is replaced by the links
    let mut odd = task(json!({"code_reviews": "CR-1"}));
    odd.link_code_review(&first, true);
    assert_eq!(json!(odd)["code_reviews"], json!([stored(&first)]));
}

#[test]
fn a_pull_request_link_moves_with_the_repository() {
    let mut t =
        task(json!({"pr": {"number": 1, "url": "https://a.com/o/r/pull/1", "title": "kept"}}));
    assert!(!t.move_pull_request("https://b.com/o/r", "https://c.com/o/r"));
    assert!(t.move_pull_request("https://a.com/o/r", "https://c.com/o/r"));
    assert_eq!(
        json!(t)["pr"],
        json!({"number": 1, "url": "https://c.com/o/r/pull/1", "title": "kept"})
    );
    for mut none in [task(json!({})), task(json!({"pr": {"number": 1}}))] {
        assert!(!none.move_pull_request("https://a.com", "https://c.com"));
    }
}

#[test]
fn what_it_came_from_is_named_once_an_item_or_a_task() {
    let source = |id: &str| Source::parse(id).unwrap();
    let mut t = task(json!({}));
    t.record_source(&source("IN-3"));
    t.record_source(&source("IN-4"));
    t.record_source(&source("IN-3"));
    let split = "01a00000-0000-7000-8000-000000000001";
    t.record_source(&source(split));
    t.record_source(&source(&format!("abcd1234:{split}")));
    assert_eq!(
        json!(t),
        json!({"from": ["IN-3", "IN-4", split, format!("abcd1234:{split}")]})
    );
    let kinds: Vec<bool> = t.sources().map(|s| matches!(s, Source::Item(_))).collect();
    assert_eq!(kinds, [true, true, false, false]);
    let mut odd = task(json!({"from": "IN-1"}));
    odd.record_source(&source("IN-3"));
    assert_eq!(json!(odd), json!({"from": ["IN-3"]}));
}

#[test]
fn the_project_that_left_it_is_recorded() {
    let mut t = task(json!({"id": "T-1"}));
    t.record_from_project(&ProjectReference::parse("abcd1234").unwrap());
    assert_eq!(json!(t), json!({"id": "T-1", "from_project": "abcd1234"}));
    assert_eq!(t.from_project().unwrap().as_str(), "abcd1234");
}

#[test]
fn the_sprint_review_is_awaited_then_passed() {
    let mut t = task(json!({}));
    t.await_sprint_review();
    assert!(t.awaits_sprint_review());
    t.pass_sprint_review();
    assert!(!t.awaits_sprint_review());
    assert_eq!(json!(t), json!({"sprint_review": "reviewed"}));
}

#[test]
fn a_task_waits_as_another_working_copy_recorded_it() {
    let record = waiting(
        json!({"status": "blocked", "waiting_on": "user", "questions": ["Q"], "review_state": ""}),
    );
    let mut t = task(json!({"id": "T-1", "status": "todo"}));
    t.wait_as(&record);
    assert_eq!(
        json!(t),
        json!({"id": "T-1", "status": "blocked", "waiting_on": "user", "questions": ["Q"]}),
        "what the record leaves empty isn't taken"
    );
    let in_review = waiting(
        json!({"status": "in_review", "waiting_on": "", "questions": [], "review_state": "waiting"}),
    );
    let mut reviewed = task(json!({"id": "T-2"}));
    reviewed.wait_as(&in_review);
    assert_eq!(
        json!(reviewed),
        json!({"id": "T-2", "status": "in_review", "review_state": "waiting"})
    );
    // A record without a status leaves the task's own
    let mut bare = task(json!({"status": "todo"}));
    bare.wait_as(&WaitingEntry::default());
    assert_eq!(json!(bare), json!({"status": "todo"}));
    // A question longer than a note is left out
    let long = waiting(json!({"status": "blocked", "questions": ["q".repeat(MAX_NOTE + 1), "Q"]}));
    let mut t = task(json!({}));
    t.wait_as(&long);
    assert_eq!(json!(t)["questions"], json!(["Q"]));
}

#[test]
fn a_change_records_when_and_by_whom_when_someone_is_named() {
    let mut t = task(json!({"id": "T-1"}));
    t.touch(None, at(EARLIER));
    assert_eq!(json!(t), json!({"id": "T-1", "updated_at": EARLIER}));
    t.touch(Some(&Actor::named("")), at(EARLIER));
    assert_eq!(json!(t), json!({"id": "T-1", "updated_at": EARLIER}));
    t.touch(Some(&Actor::named("claude:a")), at(AT));
    assert_eq!(
        json!(t),
        json!({"id": "T-1", "updated_at": AT, "updated_by": "claude:a"})
    );
}

#[test]
fn back_to_todo_clears_the_attempt_and_keeps_the_commit_when_asked() {
    let vocab = Vocabulary::default();
    let (start, now) = ("2026-01-01T00:00:00Z", "2026-01-01T01:00:00Z");
    let mut t = task(
        json!({"id": "T-1", "status": "in_progress", "started_at": start, "started_by": "a", "commit": "abc"}),
    );
    t.back_to_todo(&vocab, Some(&Actor::named("bob")), at(now), true);
    // The attempt is kept, so its work still counts (ATM-721)
    assert_eq!(
        json!(t),
        json!({"id": "T-1", "status": "todo", "commit": "abc",
               "attempts": [{"from": start, "to": now, "by": "a"}],
               "updated_at": now, "updated_by": "bob"})
    );
    // A task not started records no attempt
    t.back_to_todo(&vocab, None, at("2026-01-01T02:00:00Z"), false);
    assert!(t.commit().is_none());
    assert_eq!(json!(t).get("commit"), None);
    assert_eq!(json!(t)["attempts"].as_array().unwrap().len(), 1);
}

#[test]
fn back_to_todo_ends_the_attempt_where_its_work_stopped() {
    let vocab = Vocabulary::default();
    for (status, stopped) in [
        ("done", "completed_at"),
        ("skipped", "skipped_at"),
        ("in_review", "review_requested_at"),
        ("blocked", "blocked_at"),
    ] {
        let mut t =
            task(json!({"id": "T-1", "status": status, "started_at": EARLIER, stopped: EARLIER}));
        t.back_to_todo(&vocab, None, at(AT), true);
        assert_eq!(
            json!(t)["attempts"],
            json!([{"from": EARLIER, "to": EARLIER}]),
            "{status}"
        );
    }
    // A project's own first to-do status
    let own = Vocabulary::of_info(
        &serde_json::from_value(json!({"statuses": [
            {"id": "backlog", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "shipped", "kind": "done"}
        ]}))
        .unwrap(),
    )
    .unwrap();
    let mut t = task(json!({"id": "T-1", "status": "doing"}));
    t.back_to_todo(&own, None, at(AT), true);
    assert_eq!(json!(t)["status"], json!("backlog"));
}

#[test]
fn an_attempt_ends_once_never_before_it_started_by_who_started_it() {
    let mut t = task(json!({"id": "T-1", "started_at": AT, "agent": "claude:a"}));
    // Ended before it started (a clock behind): at its start
    t.end_attempt(at(EARLIER), Some(Outcome::Lapsed));
    t.end_attempt(at("2026-05-01T09:00:00Z"), None);
    assert_eq!(
        json!(t)["attempts"],
        json!([{"from": AT, "to": AT, "outcome": "lapsed", "by": "claude:a"}])
    );
    let mut never = task(json!({"id": "T-2"}));
    never.end_attempt(at(AT), None);
    assert_eq!(json!(never), json!({"id": "T-2"}));
}

#[test]
fn a_history_that_isnt_a_list_starts_again_and_one_with_junk_loses_it() {
    let mut t = task(json!({
        "blocks": "broken", "waiting_on": "user", "blocked_at": EARLIER,
        "reviews": [3, {"from": EARLIER, "to": AT, "x": 1}], "review_requested_at": EARLIER
    }));
    t.end_block(at(AT));
    t.end_review_round(at(AT));
    let t = json!(t);
    assert_eq!(
        t["blocks"],
        json!([{"from": EARLIER, "to": AT, "on": "user"}])
    );
    assert_eq!(
        t["reviews"],
        json!([{"from": EARLIER, "to": AT, "x": 1}, {"from": EARLIER, "to": AT}])
    );
}

/// A time of the wrong type is no time: a block, a review round or an attempt from it isn't recorded
#[test]
fn a_stretch_whose_start_isnt_a_time_isnt_recorded() {
    let vocab = Vocabulary::default();
    let mut t = task(json!({
        "status": "in_progress", "started_at": "soon", "blocked_at": 5, "review_requested_at": "x"
    }));
    t.end_block(at(AT));
    t.end_review_round(at(AT));
    t.back_to_todo(&vocab, None, at(AT), true);
    let t = json!(t);
    for history in ["blocks", "reviews", "attempts"] {
        assert_eq!(t.get(history), None, "{history}");
    }
    assert_eq!(t.get("started_at"), None, "the attempt's fields go still");
}

#[test]
fn back_to_todo_removes_the_attempts_fields_of_the_wrong_type_too() {
    let vocab = Vocabulary::default();
    let mut t = task(
        json!({"id": "T-1", "status": "blocked", "questions": "Q", "agent": 7, "resolution": []}),
    );
    t.back_to_todo(&vocab, None, at(AT), true);
    assert_eq!(
        json!(t),
        json!({"id": "T-1", "status": "todo", "updated_at": AT})
    );
}
