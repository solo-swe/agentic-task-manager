//! An item given out after a move or where it is shown, what its tasks are now, and its thread as it reads.

use serde_json::{Value, json};

use super::{ChangedItem, ShownItem, TaskState};
use crate::inbox::{Inbox, InboxItem, ReplyKind};
use crate::vocabulary::Kind;
use crate::{Actor, Instant, ProjectReference, ReplyId, SprintId, StatusId, TaskHandle};

const AT: &str = "2026-12-09T10:00:00Z";

fn at() -> Instant {
    Instant::parse(AT).unwrap()
}

fn actor(name: &str) -> Actor {
    Actor::named(name)
}

fn task(handle: &str) -> TaskHandle {
    TaskHandle::parse(handle).unwrap()
}

fn status(id: &str) -> StatusId {
    StatusId::parse(id).unwrap()
}

fn item(stored: &Value) -> InboxItem {
    let inbox = Inbox::read(json!({"items": [stored]})).expect("an inbox");
    inbox.items()[0].clone()
}

fn own() -> TaskState {
    TaskState::Own {
        key: task("ATM-7"),
        found: true,
        name: "Seven".into(),
        status: Some(status("done")),
        kind: Some(Kind::Done),
        archived: true,
        sprint: None,
    }
}

fn elsewhere() -> TaskState {
    TaskState::Elsewhere {
        key: task("LFB-2"),
        found: true,
        project: Some("Library".into()),
        name: None,
        status: Some(status("todo")),
        kind: None,
        archived: false,
    }
}

#[test]
fn a_tasks_state_is_served_by_where_it_was_found() {
    assert_eq!(
        serde_json::to_value(own()).unwrap(),
        json!({
            "key": "ATM-7", "found": true, "name": "Seven", "status": "done", "kind": "done",
            "archived": true
        })
    );
    let in_sprint = TaskState::Own {
        key: task("ATM-8"),
        found: true,
        name: "Eight".into(),
        status: None,
        kind: None,
        archived: false,
        sprint: Some(SprintId::parse("S1").unwrap()),
    };
    let served = serde_json::to_value(in_sprint).unwrap();
    assert_eq!(
        (&served["sprint"], &served["status"]),
        (&json!("S1"), &json!(null))
    );
    assert_eq!(
        serde_json::to_value(elsewhere()).unwrap(),
        json!({
            "key": "LFB-2", "found": true, "project": "Library", "name": null, "status": "todo",
            "kind": null, "archived": false
        })
    );
    assert_eq!(
        serde_json::to_value(TaskState::missing(&task("ATM-9"))).unwrap(),
        json!({"key": "ATM-9", "found": false})
    );
}

#[test]
fn a_tasks_state_is_read_whatever_it_is() {
    let missing = TaskState::missing(&task("ATM-9"));
    for (state, key, found, status, name, archived) in [
        (own(), "ATM-7", true, Some("done"), Some("Seven"), true),
        (elsewhere(), "LFB-2", true, Some("todo"), None, false),
        (missing, "ATM-9", false, None, None, false),
    ] {
        assert_eq!(
            (
                state.key(),
                state.found(),
                state.status().map(StatusId::as_str),
                state.name(),
                state.archived()
            ),
            (&task(key), found, status, name, archived)
        );
    }
}

#[test]
fn an_item_after_a_move_is_served_as_the_file_has_it_with_its_name() {
    let changed = ChangedItem {
        item: InboxItem::new(3, "an idea", &actor("Ada"), at(), None),
        project_key: Some(crate::ProjectKey::parse("ATM").unwrap()),
    };
    assert_eq!(changed.key(), "ATM-IN-3");
    let served = serde_json::to_value(&changed).unwrap();
    assert_eq!(
        (&served["id"], &served["key"]),
        (&json!("IN-3"), &json!("ATM-IN-3"))
    );
    assert_eq!(
        served.get("open_questions"),
        None,
        "its thread isn't read for it"
    );
    let mut item = serde_json::to_value(&changed.item).unwrap();
    item["key"] = json!("ATM-IN-3");
    assert_eq!(
        serde_json::to_string(&served).unwrap(),
        serde_json::to_string(&item).unwrap(),
        "the file's fields in their order, then its name"
    );
    let unkeyed = ChangedItem {
        project_key: None,
        ..changed
    };
    assert_eq!(unkeyed.key(), "IN-3");
}

#[test]
fn a_shown_item_is_served_with_its_tasks_states_and_where_its_thread_stands() {
    let mut injected = InboxItem::new(4, "an idea", &actor("Ada"), at(), None);
    injected.inject(&[task("ATM-7"), task("ATM-9")], &actor("Ada"), at());
    let shown = ShownItem {
        item: injected,
        project_key: None,
        task_states: Some(vec![own(), TaskState::missing(&task("ATM-9"))]),
    };
    assert_eq!(shown.key(), "IN-4");
    let served = serde_json::to_value(&shown).unwrap();
    assert_eq!(
        served["task_states"],
        json!([
            {"key": "ATM-7", "found": true, "name": "Seven", "status": "done", "kind": "done", "archived": true},
            {"key": "ATM-9", "found": false}
        ])
    );
    assert_eq!(
        (
            &served["key"],
            &served["waiting_on_requester"],
            &served["open_questions"]
        ),
        (&json!("IN-4"), &json!(false), &json!([]))
    );
    let unread = ShownItem {
        task_states: None,
        ..shown
    };
    assert_eq!(json!(unread).get("task_states"), None);
}

#[test]
fn a_thread_reads_each_reply_with_whether_a_question_is_still_open() {
    let asked = item(
        &json!({"id": "IN-1", "state": "created", "text": "t", "replies": [
            {"id": "r1", "kind": "question", "by": "claude:1", "at": AT, "body": "a?"},
            {"id": "r2", "kind": "answer", "answers": "r1", "by": "Ada", "at": AT, "body": "a", "from_project": "LFB"},
            {"id": "r3", "kind": "question", "by": "claude:1", "at": AT, "body": "b?"},
            {"id": "r4", "kind": "shout"},
            7
        ]}),
    );
    let thread = asked.thread();
    assert_eq!(thread.len(), 5);
    assert_eq!(
        thread
            .iter()
            .map(|r| (r.id.as_ref().map(ReplyId::as_str), r.kind, r.open))
            .collect::<Vec<_>>(),
        [
            (Some("r1"), Some(ReplyKind::Question), false),
            (Some("r2"), Some(ReplyKind::Answer), false),
            (Some("r3"), Some(ReplyKind::Question), true),
            (Some("r4"), None, false),
            (None, None, false),
        ]
    );
    let answer = &thread[1];
    assert_eq!(
        (
            answer.by.as_ref(),
            answer.at,
            answer.body.as_str(),
            answer.answers.as_ref().map(ReplyId::as_str),
            answer.from_project.as_ref()
        ),
        (
            Some(&actor("Ada")),
            Some(at()),
            "a",
            Some("r1"),
            Some(&ProjectReference::parse("LFB").unwrap())
        )
    );
    // A reply without a time, or with text that isn't one, has none
    assert_eq!((thread[3].at, thread[4].at), (None, None));
    let odd =
        item(&json!({"id": "IN-3", "state": "created", "replies": [{"id": "r1", "at": "soon"}]}));
    assert_eq!(odd.thread()[0].at, None);
    assert_eq!(
        (asked.text(), asked.reason(), asked.decided_by()),
        ("t", None, None)
    );
    let mut discarded = asked.clone();
    discarded.discard("no", &actor("Ada"), at());
    assert_eq!(
        (discarded.reason(), discarded.decided_by()),
        (Some("no"), Some(&actor("Ada")))
    );
    assert_eq!(
        item(&json!({"id": "IN-2", "state": "created"})).thread(),
        []
    );
}
