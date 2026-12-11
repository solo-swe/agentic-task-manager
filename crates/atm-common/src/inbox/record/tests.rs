//! An inbox read only when it is one, written back as it was read, and changed by what happens to its items: one
//! added, some moved out or in, the next number never behind an item's.

use serde_json::{Value, json};

use super::Inbox;
use crate::Instant;
use crate::inbox::{InboxItem, InboxState};

fn inbox(stored: Value) -> Inbox {
    Inbox::read(stored).expect("an inbox")
}

/// The inbox as its file keeps it.
fn stored(inbox: &Inbox) -> Value {
    serde_json::to_value(inbox).unwrap()
}

fn numbers(inbox: &Inbox) -> Vec<u64> {
    inbox.items().iter().map(InboxItem::number).collect()
}

#[test]
fn an_empty_inbox_is_the_first_version_with_no_items_and_the_number_one_next() {
    let empty = Inbox::empty();
    assert_eq!(
        serde_json::to_string(&empty).unwrap(),
        r#"{"version":1,"next":1,"items":[]}"#
    );
    assert_eq!(stored(&empty), stored(&Inbox::default()));
    assert_eq!((empty.items().len(), empty.next_number()), (0, 1));
    assert_eq!(inbox(stored(&empty)), empty);
}

#[test]
fn a_value_that_is_no_inbox_is_refused_saying_what_is_wrong() {
    for (stored, says) in [
        (json!([]), "not an object"),
        (json!({"version": 2, "items": []}), "version 2"),
        (json!({"version": "1", "items": []}), "version \"1\""),
        (json!({"next": 1}), "no list of items"),
        (json!({"items": {}}), "no list of items"),
        (json!({"items": [{"state": "created"}]}), "without an ID"),
        (json!({"items": ["IN-1"]}), "without an ID"),
        (
            json!({"items": [{"id": "T-1", "state": "created"}]}),
            "no item ID",
        ),
        (
            json!({"items": [{"id": "IN-1", "state": "created"}, {"id": "in-1", "state": "created"}]}),
            "twice",
        ),
        (json!({"items": [{"id": "IN-1", "state": "done"}]}), "state"),
        (json!({"items": [{"id": "IN-1"}]}), "state"),
        (json!({"version": null, "items": []}), "version null"),
        (
            json!({"items": [{"id": "IN-1", "state": "created"}, 3]}),
            "without an ID",
        ),
    ] {
        let error = Inbox::read(stored.clone()).unwrap_err();
        assert_eq!(error.code(), 2, "{stored}");
        let text = error.to_string();
        assert!(
            text.starts_with("the inbox: ") && text.contains(says),
            "{stored}: {text}"
        );
    }
}

#[test]
fn an_inbox_read_and_written_again_is_unchanged_with_what_atm_doesnt_know() {
    let stored = json!({
        "note": "kept",
        "items": [
            {"state": "created", "id": "IN-2", "x": {"y": 1}},
            {"id": "IN-1", "state": "injected", "tasks": ["ATM-1"]}
        ],
        "next": 9
    });
    let read = inbox(stored.clone());
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        serde_json::to_string(&stored).unwrap(),
        "every field keeps its place, the version it didn't have isn't added"
    );
    assert_eq!(numbers(&read), [2, 1]);
    assert_eq!(read.items()[1].state(), InboxState::Injected);
}

#[test]
fn the_next_number_is_past_every_item_and_the_files_own() {
    for (stored, next) in [
        (
            json!({"next": 7, "items": [{"id": "IN-3", "state": "created"}]}),
            7,
        ),
        (
            json!({"next": 2, "items": [{"id": "IN-9", "state": "created"}]}),
            10,
        ),
        (json!({"items": []}), 1),
        (json!({"next": 0, "items": []}), 1),
        (json!({"next": "5", "items": []}), 1),
    ] {
        assert_eq!(inbox(stored.clone()).next_number(), next, "{stored}");
    }
}

#[test]
fn an_item_added_is_the_last_and_the_next_number_is_past_it() {
    let mut read = inbox(json!({"items": [{"id": "IN-1", "state": "discarded"}]}));
    let number = read.next_number();
    read.add(InboxItem::new(
        number,
        "an idea",
        &crate::Actor::named("Ada"),
        Instant::parse("2026-12-09T10:00:00Z").unwrap(),
        None,
    ));
    assert_eq!(numbers(&read), [1, 2]);
    assert_eq!(read.next_number(), 3);
    let written = stored(&read);
    assert_eq!(
        (&written["version"], &written["next"]),
        (&json!(1), &json!(3))
    );
    read.item_mut(2).expect("the new one").discard(
        "no",
        &crate::Actor::named("Ada"),
        Instant::EPOCH,
    );
    assert_eq!(read.items()[1].state(), InboxState::Discarded);
    assert!(read.item_mut(7).is_none());
}

#[test]
fn items_taken_leave_the_others_in_their_order_and_join_another_inbox_as_they_are() {
    let mut read = inbox(json!({"next": 5, "items": [
        {"id": "IN-1", "state": "discarded"},
        {"id": "IN-2", "state": "created"},
        {"id": "IN-3", "state": "injected", "x": 1},
        {"id": "IN-4", "state": "created"}
    ]}));
    let decided = read.take(|item| item.state().decided());
    assert_eq!(numbers(&read), [2, 4]);
    assert_eq!(read.next_number(), 5, "the numbers given stay given");
    assert_eq!(read.take(|_| false), []);
    let mut archive = inbox(json!({"items": [{"id": "IN-9", "state": "discarded"}]}));
    archive.take_in(decided);
    archive.mark_version();
    assert_eq!(
        stored(&archive),
        json!({"items": [
            {"id": "IN-9", "state": "discarded"},
            {"id": "IN-1", "state": "discarded"},
            {"id": "IN-3", "state": "injected", "x": 1}
        ], "version": 1})
    );
    archive.set_next_number(12);
    assert_eq!(archive.next_number(), 12);
}

/// Its own fields only: an item's are the item's
#[test]
fn an_inbox_names_its_malformed_fields_not_those_it_doesnt_know() {
    let read = inbox(json!({"version": 1, "next": "x", "custom": 1, "items": [
        {"id": "IN-1", "state": "created", "created_at": 5}
    ]}));
    assert_eq!(
        crate::json_record::held_by_name(&read.malformed_fields()),
        [("next", "'x'".into())]
    );
}
