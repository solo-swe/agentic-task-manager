use serde_json::{Value, json};

use super::name_of;
use crate::inbox::InboxItem;
use crate::task::{NoteId, NoteKind};
use crate::{Task, TaskHandle, TaskId};

const ID: &str = "01a29606-e8d7-74f6-b361-01bd5144f87c";

fn item(stored: Value) -> InboxItem {
    serde_json::from_value(stored).expect("an object")
}

fn task_of(item: &InboxItem) -> Task {
    item.to_task(&TaskId::parse(ID).unwrap())
}

fn written(task: &Task) -> Value {
    serde_json::to_value(task).unwrap()
}

fn stored(item: &InboxItem) -> Value {
    serde_json::to_value(item).unwrap()
}

fn handle(key: &str) -> TaskHandle {
    TaskHandle::parse(key).unwrap()
}

#[test]
fn a_name_is_the_texts_first_line_that_says_something() {
    for (text, name) in [
        (
            "Fix the sidebar's **scope**\n\nIt forgets the project.",
            "Fix the sidebar's **scope**",
        ),
        ("\n  \n  An idea  \nmore", "An idea"),
        ("one line", "one line"),
        ("", ""),
        (" \n ", ""),
    ] {
        assert_eq!(name_of(text), name, "{text:?}");
    }
}

#[test]
fn an_open_item_is_a_task_created_and_shows_as_the_item_it_was() {
    let open = item(json!({
        "id": "IN-12",
        "text": "Fix the sidebar\n\nIt forgets the project.",
        "state": "created",
        "created_at": "2026-11-24T09:00:00Z",
        "created_by": "Ana",
        "updated_at": "2026-11-25T09:00:00Z",
        "updated_by": "Bo",
        "from_project": "CMD",
    }));
    let task = task_of(&open);
    assert_eq!(
        written(&task),
        json!({
            "id": ID,
            "name": "Fix the sidebar",
            "number": 12,
            "description": "Fix the sidebar\n\nIt forgets the project.",
            "status": "created",
            "created_at": "2026-11-24T09:00:00Z",
            "updated_at": "2026-11-25T09:00:00Z",
            "created_by": "Ana",
            "updated_by": "Bo",
            "from_project": "CMD",
        })
    );
    assert_eq!(
        stored(&InboxItem::of_task(&task, Vec::new())),
        stored(&open)
    );
}

#[test]
fn a_discarded_item_is_skipped_with_its_reason_as_an_outcome_note() {
    let discarded = item(json!({
        "id": "IN-3",
        "text": "maybe a dark sidebar?",
        "state": "discarded",
        "created_at": "2026-11-24T09:00:00Z",
        "created_by": "Ana",
        "updated_at": "2026-11-26T09:00:00Z",
        "reason": "Not now",
        "decided_at": "2026-11-26T09:00:00Z",
        "decided_by": "claude:abc",
    }));
    let task = task_of(&discarded);
    let stored_task = written(&task);
    assert_eq!(stored_task["status"], "discarded");
    assert_eq!(stored_task["skipped_at"], "2026-11-26T09:00:00Z");
    let note = NoteId::of(
        NoteKind::Outcome,
        "Not now",
        Some("claude:abc"),
        crate::Instant::parse("2026-11-26T09:00:00Z").unwrap(),
    );
    assert_eq!(
        stored_task["notes"],
        json!([{"id": note.as_str(), "at": "2026-11-26T09:00:00Z", "kind": "outcome", "text": "Not now", "by": "claude:abc"}])
    );
    let shown = stored(&InboxItem::of_task(&task, Vec::new()));
    for field in ["state", "reason", "decided_at", "decided_by", "text"] {
        assert_eq!(shown[field], stored(&discarded)[field], "{field}");
    }
}

#[test]
fn a_restored_item_shows_no_reason_though_its_task_keeps_the_note() {
    let discarded = item(json!({
        "id": "IN-3", "text": "x", "state": "discarded", "reason": "Not now",
        "decided_at": "2026-11-26T09:00:00Z", "decided_by": "Ana",
    }));
    let mut task = task_of(&discarded);
    task.set_status(&crate::StatusId::parse("created").unwrap());
    let shown = stored(&InboxItem::of_task(&task, Vec::new()));
    assert_eq!(shown["state"], "created");
    for gone in ["reason", "decided_at", "decided_by"] {
        assert!(shown.get(gone).is_none(), "{gone}: {shown}");
    }
    assert_eq!(task.notes().next().unwrap().kind(), Some(NoteKind::Outcome));
}

#[test]
fn an_injected_item_is_done_and_shows_the_tasks_made_from_it() {
    let injected = item(json!({
        "id": "IN-4", "text": "x", "state": "injected",
        "tasks": ["ATM-12"],
        "decided_at": "2026-11-26T09:00:00Z", "decided_by": "claude:abc",
    }));
    let task = task_of(&injected);
    let stored_task = written(&task);
    assert_eq!(stored_task["status"], "injected");
    assert_eq!(stored_task["completed_at"], "2026-11-26T09:00:00Z");
    assert_eq!(stored_task["completed_by"], "claude:abc");
    assert!(stored_task.get("tasks").is_none() && stored_task.get("from").is_none());
    let shown = stored(&InboxItem::of_task(&task, vec![handle("ATM-12")]));
    for field in ["state", "tasks", "decided_at", "decided_by"] {
        assert_eq!(shown[field], stored(&injected)[field], "{field}");
    }
    let none = stored(&InboxItem::of_task(&task, Vec::new()));
    assert!(none.get("tasks").is_none(), "{none}");
}

#[test]
fn replies_are_threads_of_the_conversation_and_show_as_the_thread_again() {
    let asked = item(json!({
        "id": "IN-1", "text": "x", "state": "created", "created_by": "Ana",
        "replies": [
            {"id": "r1", "kind": "question", "by": "claude:abc", "at": "2026-11-24T10:00:00Z", "body": "Which page?"},
            {"id": "r2", "kind": "note", "by": "claude:abc", "at": "2026-11-24T11:00:00Z", "body": "Looks like ATM-12"},
            {"id": "r3", "kind": "answer", "answers": "r1", "by": "Ana", "at": "2026-11-24T12:00:00Z",
             "body": "The board", "from_project": "CMD"},
        ],
    }));
    let task = task_of(&asked);
    let stored_task = written(&task);
    assert_eq!(
        stored_task["comments"],
        json!([
            {"id": "c1", "at": "2026-11-24T10:00:00Z", "by": "claude:abc", "text": "Which page?", "issue": true},
            {"id": "c2", "at": "2026-11-24T11:00:00Z", "by": "claude:abc", "text": "Looks like ATM-12"},
            {"id": "c3", "at": "2026-11-24T12:00:00Z", "by": "Ana", "reply_to": "c1", "text": "The board",
             "issue": false, "from_project": "CMD"},
        ])
    );
    assert!(stored_task.get("notes").is_none(), "{stored_task}");
    assert!(task.threads().iter().all(|t| !t.open), "answered");
    let shown = InboxItem::of_task(&task, Vec::new());
    assert_eq!(stored(&shown)["replies"], stored(&asked)["replies"]);
    assert!(shown.open_questions().is_empty() && !shown.waits_on_requester());
}

#[test]
fn a_tasks_own_note_shows_as_a_note_after_the_comments() {
    let asked = item(json!({
        "id": "IN-1", "text": "x", "state": "created",
        "replies": [{"id": "r1", "kind": "question", "by": "Bo", "at": "2026-11-24T10:00:00Z", "body": "?"}],
    }));
    let mut task = task_of(&asked);
    let text = crate::task::NoteText::try_from("noted").unwrap();
    let at = crate::Instant::parse("2026-11-24T09:00:00Z").unwrap();
    task.add_note(NoteKind::Note, &text, None, at);
    assert_eq!(
        stored(&InboxItem::of_task(&task, Vec::new()))["replies"],
        json!([
            {"id": "r2", "kind": "note", "at": "2026-11-24T09:00:00Z", "body": "noted"},
            {"id": "r1", "kind": "question", "by": "Bo", "at": "2026-11-24T10:00:00Z", "body": "?"},
        ])
    );
}

#[test]
fn an_unanswered_question_is_an_open_issue_and_the_item_waits_on_its_requester() {
    let asked = item(json!({
        "id": "IN-1", "text": "x", "state": "created", "created_by": "Ana",
        "replies": [{"id": "r1", "kind": "question", "by": "claude:abc", "at": "2026-11-24T10:00:00Z", "body": "?"}],
    }));
    let task = task_of(&asked);
    assert!(task.threads()[0].open);
    assert!(InboxItem::of_task(&task, Vec::new()).waits_on_requester());
}

#[test]
fn a_reply_that_cant_be_carried_over_is_left_out() {
    let odd = item(json!({
        "id": "IN-1", "text": "x", "state": "created",
        "replies": [
            {"id": "r1", "kind": "note", "at": "2026-11-24T10:00:00Z"},
            {"id": "r2", "kind": "note", "body": "no time"},
            {"id": "r3", "kind": "answer", "answers": "r9", "at": "2026-11-24T10:00:00Z", "body": "to nothing"},
            {"id": "r4", "kind": "note", "at": "2026-11-24T10:00:00Z", "body": "kept"},
        ],
    }));
    let task = task_of(&odd);
    let kept: Vec<_> = task.comments().filter_map(|c| c.text()).collect();
    assert_eq!(kept, ["kept"]);
}

#[test]
fn a_reply_without_a_time_or_a_kind_is_carried_over() {
    let undated = item(json!({
        "id": "IN-1", "text": "x", "state": "created", "created_at": "2026-11-24T09:00:00Z",
        "updated_at": "2026-11-25T09:00:00Z",
        "replies": [{"id": "r1", "kind": "question", "body": "?"}, {"id": "r2", "body": "seen"}],
    }));
    let task = task_of(&undated);
    let at = task.comments().next().and_then(crate::task::Comment::at);
    assert_eq!(
        at.map(|a| a.to_string()).as_deref(),
        Some("2026-11-25T09:00:00Z")
    );
    let shown = stored(&InboxItem::of_task(&task, Vec::new()));
    assert_eq!(shown["replies"][1]["kind"], "note");
    assert_eq!(shown["replies"][1]["body"], "seen");
}
