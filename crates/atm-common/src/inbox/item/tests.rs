//! An item read by what it is, moved between its states by what each move records, its thread of replies, and what
//! atm serves of it beside what the file keeps.

use std::sync::LazyLock;

use serde_json::{Value, json};

use super::{InboxItem, InboxReply, NewReply};
use crate::inbox::{InboxState, ReplyKind, ShownItem, TaskState};
use crate::{Actor, Instant, ItemId, ProjectReference, ReplyId, TaskHandle};

const AT: &str = "2026-12-09T10:00:00Z";
const LATER: &str = "2026-12-10T10:00:00Z";

static ADA: LazyLock<Actor> = LazyLock::new(|| actor("Ada"));

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn actor(name: &str) -> Actor {
    Actor::named(name)
}

fn project(reference: &str) -> ProjectReference {
    ProjectReference::parse(reference).unwrap()
}

fn task(handle: &str) -> TaskHandle {
    TaskHandle::parse(handle).unwrap()
}

fn reply(id: &str) -> ReplyId {
    ReplyId::parse(id).unwrap()
}

fn item(stored: Value) -> InboxItem {
    serde_json::from_value(stored).expect("an object")
}

/// The item as its file keeps it.
fn stored(item: &InboxItem) -> Value {
    serde_json::to_value(item).unwrap()
}

/// The item as atm lists and shows it.
fn served(
    item: &InboxItem,
    project_key: Option<&str>,
    task_states: Option<Vec<TaskState>>,
) -> Value {
    json!(ShownItem {
        item: item.clone(),
        project_key: project_key.map(|k| crate::ProjectKey::parse(k).unwrap()),
        task_states,
    })
}

fn thread() -> Value {
    json!([
        {"id": "r1", "kind": "question", "body": "a?"},
        {"id": "r2", "kind": "note", "body": "n"},
        {"id": "r3", "kind": "question", "body": "b?"},
        {"id": "r4", "kind": "answer", "answers": "r1", "body": "a"},
    ])
}

fn with_thread(state: &str) -> InboxItem {
    item(json!({"id": "IN-1", "state": state, "replies": thread()}))
}

fn note(body: &str) -> NewReply<'_> {
    NewReply {
        kind: ReplyKind::Note,
        by: &ADA,
        at: at(LATER),
        body,
        answers: None,
        from_project: None,
    }
}

#[test]
fn a_new_item_is_open_with_who_noted_it_when_and_where_it_came_from() {
    let own = InboxItem::new(12, "an idea", &actor("Ada"), at(AT), None);
    assert_eq!(
        serde_json::to_string(&own).unwrap(),
        r#"{"id":"IN-12","text":"an idea","state":"created","created_at":"2026-12-09T10:00:00Z","created_by":"Ada","updated_at":"2026-12-09T10:00:00Z"}"#
    );
    assert_eq!(
        (
            own.id(),
            own.number(),
            own.state(),
            own.created_by(),
            own.from_project()
        ),
        (
            Some(&ItemId::numbered(12)),
            12,
            InboxState::Created,
            Some(&*ADA),
            None
        )
    );
    let foreign = InboxItem::new(
        3,
        "a finding",
        &actor("claude:1"),
        at(AT),
        Some(&project("LFB")),
    );
    assert_eq!(foreign.from_project(), Some(&project("LFB")));
    assert_eq!(stored(&foreign)["from_project"], "LFB");
}

#[test]
fn what_an_item_doesnt_have_is_absent() {
    let bare = item(json!({"id": "IN-2", "state": "created"}));
    assert_eq!(
        (bare.created_by(), bare.from_project(), bare.decided_at()),
        (None, None, None)
    );
    assert_eq!((bare.tasks().count(), bare.reply_count()), (0, 0));
    let odd = item(json!({"id": "IN-2", "state": "created", "tasks": "ATM-1", "replies": {}}));
    assert_eq!((odd.tasks().count(), odd.reply_count()), (0, 0));
}

#[test]
fn an_edit_changes_the_text_and_records_who_and_when() {
    let mut open = InboxItem::new(1, "an idea", &actor("Ada"), at(AT), None);
    open.edit("a better idea", &actor("Grace"), at(LATER));
    assert_eq!(
        stored(&open),
        json!({
            "id": "IN-1", "text": "a better idea", "state": "created", "created_at": AT,
            "created_by": "Ada", "updated_at": LATER, "updated_by": "Grace"
        })
    );
}

#[test]
fn a_discard_records_its_reason_and_a_restore_takes_the_decision_away() {
    let mut open = InboxItem::new(1, "an idea", &actor("Ada"), at(AT), None);
    open.discard("a duplicate", &actor("claude:1"), at(LATER));
    assert_eq!(open.state(), InboxState::Discarded);
    assert_eq!(open.decided_at(), Some(at(LATER)));
    let written = stored(&open);
    assert_eq!(
        (
            &written["reason"],
            &written["decided_by"],
            &written["updated_at"]
        ),
        (&json!("a duplicate"), &json!("claude:1"), &json!(LATER))
    );
    open.restore(&actor("Ada"), at(AT));
    assert_eq!(
        stored(&open),
        json!({
            "id": "IN-1", "text": "an idea", "state": "created", "created_at": AT,
            "created_by": "Ada", "updated_at": AT, "updated_by": "Ada"
        })
    );
}

#[test]
fn an_injection_records_the_tasks_the_item_became() {
    let mut open = InboxItem::new(1, "an idea", &actor("Ada"), at(AT), None);
    open.inject(
        &[task("ATM-7"), task("ATM-8")],
        &actor("claude:1"),
        at(LATER),
    );
    assert_eq!(open.state(), InboxState::Injected);
    assert_eq!(
        open.tasks().collect::<Vec<_>>(),
        [&task("ATM-7"), &task("ATM-8")]
    );
    let written = stored(&open);
    assert_eq!(
        (
            &written["decided_at"],
            &written["decided_by"],
            &written["updated_at"]
        ),
        (&json!(LATER), &json!("claude:1"), &json!(LATER))
    );
}

#[test]
fn open_questions_are_those_no_answer_names_and_an_open_item_with_one_waits() {
    let open = with_thread("created");
    assert_eq!(open.open_questions(), [reply("r3")]);
    assert!(open.waits_on_requester());
    assert_eq!(open.reply_count(), 4);
    for (id, asked) in [
        ("r1", true),
        ("r3", true),
        ("r2", false),
        ("r4", false),
        ("r9", false),
    ] {
        assert_eq!(open.asks(&reply(id)), asked, "{id}");
    }
    // Decided, the question stays open but nothing waits; none asked, nothing waits
    for decided in ["injected", "discarded"] {
        let item = with_thread(decided);
        assert_eq!(item.open_questions(), [reply("r3")]);
        assert!(!item.waits_on_requester(), "{decided}");
    }
    let quiet = item(json!({"id": "IN-2", "state": "created"}));
    assert_eq!(quiet.open_questions(), Vec::<ReplyId>::new());
    assert!(!quiet.waits_on_requester());
    // Two answers to one question: answered once is enough
    let twice = item(json!({"id": "IN-1", "state": "created", "replies": [
        {"id": "r1", "kind": "question"},
        {"id": "r2", "kind": "answer", "answers": "r1"},
        {"id": "r3", "kind": "answer", "answers": "r1"},
    ]}));
    assert_eq!(twice.open_questions(), Vec::<ReplyId>::new());
}

#[test]
fn a_reply_is_numbered_past_the_threads_highest_and_goes_last() {
    let mut quiet = InboxItem::new(1, "an idea", &actor("Ada"), at(AT), None);
    let first = quiet.add_reply(&note("looked at it"));
    assert_eq!(
        first,
        InboxReply {
            id: reply("r1"),
            kind: ReplyKind::Note,
            by: actor("Ada"),
            at: at(LATER),
            body: "looked at it".into(),
            answers: None,
            from_project: None,
        }
    );
    // Stored as it is served: without the fields it has no value for
    assert_eq!(
        stored(&quiet)["replies"],
        json!([{"id": "r1", "kind": "note", "by": "Ada", "at": LATER, "body": "looked at it"}])
    );
    assert_eq!(stored(&quiet)["replies"], json!([first]));
    assert_eq!(stored(&quiet)["updated_at"], LATER);
    // Past the highest, not the count: a thread a merge left a gap in
    let mut gapped = item(json!({"id": "IN-1", "state": "created", "replies": [
        {"id": "r7", "kind": "question"}, {"id": "odd"}, {"id": "r2", "kind": "note"}
    ]}));
    let answer = gapped.add_reply(&NewReply {
        kind: ReplyKind::Answer,
        by: &actor("claude:2"),
        at: at(LATER),
        body: "yes",
        answers: Some(&reply("r7")),
        from_project: Some(&project("LFB")),
    });
    assert_eq!(
        json!(answer),
        json!({
            "id": "r8", "kind": "answer", "by": "claude:2", "at": LATER, "body": "yes",
            "answers": "r7", "from_project": "LFB"
        })
    );
    assert_eq!(stored(&gapped)["replies"][3], json!(answer));
    assert_eq!(gapped.reply_count(), 4);
    assert_eq!(gapped.open_questions(), Vec::<ReplyId>::new());
}

#[test]
fn an_item_atm_wrote_is_written_back_byte_for_byte() {
    let mut item = InboxItem::new(1, "an idea", &actor("Ada"), at(AT), Some(&project("LFB")));
    item.add_reply(&note("looked at it"));
    item.discard("a duplicate", &actor("claude:1"), at(LATER));
    item.restore(&actor("Ada"), at(LATER));
    item.edit("a better idea", &actor("Grace"), at(LATER));
    let text = serde_json::to_string(&item).unwrap();
    let read: InboxItem = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), text);
    let older = format!(
        r#"{{"state":"injected","id":"in-3","tasks":["ATM-7"],"x":{{"y":1}},"decided_at":"{AT}","replies":[{{"body":"b","id":"r1","kind":"note","z":2}}]}}"#
    );
    let read: InboxItem = serde_json::from_str(&older).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), older);
}

/// A field of the wrong type reads as absent and is written back as it was, until a change writes it; a restore
/// forgets a reason and a decision of the wrong type too
#[test]
fn a_malformed_field_reads_as_absent_and_is_kept_until_it_is_changed() {
    let text = r#"{"id":"IN-1","state":"discarded","text":7,"created_at":"soon","reason":["x"],"decided_by":1,"replies":[{"id":"r1","kind":"riddle","at":3}]}"#;
    let mut read = item(serde_json::from_str(text).unwrap());
    assert_eq!(
        (
            read.text(),
            read.created_at(),
            read.reason(),
            read.decided_by()
        ),
        ("", None, None, None)
    );
    assert_eq!(read.thread()[0].kind, None, "a kind atm doesn't know");
    assert_eq!(serde_json::to_string(&read).unwrap(), text);
    read.restore(&actor("Ada"), at(AT));
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        format!(
            r#"{{"id":"IN-1","state":"created","text":7,"created_at":"soon","replies":[{{"id":"r1","kind":"riddle","at":3}}],"updated_at":"{AT}","updated_by":"Ada"}}"#
        )
    );
}

#[test]
fn an_item_is_served_with_its_name_and_where_its_thread_stands() {
    let open = with_thread("created");
    let served = served(&open, Some("ATM"), None);
    assert_eq!(served["key"], "ATM-IN-1");
    assert_eq!(served["open_questions"], json!(["r3"]));
    assert_eq!(served["waiting_on_requester"], true);
    let opens: Vec<&Value> = served["replies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["open"])
        .collect();
    assert_eq!(
        opens,
        [&json!(false), &Value::Null, &json!(true), &Value::Null],
        "only a question says whether it is open"
    );
    assert_eq!(served.get("task_states"), None);
    assert_eq!(
        stored(&open),
        json!({"id": "IN-1", "state": "created", "replies": thread()}),
        "none of it is stored"
    );
    assert_eq!(self::served(&open, None, None)["key"], "IN-1");
}

#[test]
fn what_its_tasks_are_now_is_served_after_its_name_when_it_was_read() {
    let mut done = InboxItem::new(4, "an idea", &actor("Ada"), at(AT), None);
    done.inject(&[task("ATM-7")], &actor("Ada"), at(LATER));
    let states = vec![TaskState::missing(&task("ATM-7"))];
    let served = served(&done, Some("ATM"), Some(states));
    assert_eq!(
        served["task_states"],
        json!([{"key": "ATM-7", "found": false}])
    );
    let names: Vec<&String> = served.as_object().unwrap().keys().collect();
    assert_eq!(
        names[names.len() - 4..],
        [
            "key",
            "task_states",
            "waiting_on_requester",
            "open_questions"
        ]
    );
    assert_eq!(served["waiting_on_requester"], false);
}

/// The item's own fields, then each reply's by its place: a reply that isn't an object is the thread's malformed entry
#[test]
fn an_item_and_its_replies_name_their_malformed_fields_not_those_they_dont_know() {
    let read = item(json!({
        "id": "IN-1", "state": "created", "custom": 1, "created_at": 5, "tasks": ["T-1", 2],
        "replies": [{"id": "r1", "at": "soon", "custom": 1}, 7, {"id": "r3", "kind": "shout"}]
    }));
    assert_eq!(
        crate::json_record::held_by_name(&read.malformed_fields()),
        [
            ("created_at", "5".into()),
            ("tasks", "2".into()),
            ("replies", "7".into())
        ]
    );
    let replies: Vec<(usize, &str, String)> = read
        .malformed_reply_fields()
        .iter()
        .map(|(at, field)| (*at, field.name(), field.held()))
        .collect();
    assert_eq!(
        replies,
        [(1, "at", "'soon'".into()), (3, "kind", "'shout'".into())]
    );
}
