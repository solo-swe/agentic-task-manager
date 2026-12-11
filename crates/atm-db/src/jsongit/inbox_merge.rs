//! Merging the inbox (docs/inbox-design.md §8, ATM-759): `inbox.json` or its archive, three versions git hands atm's
//! merge driver, merged item by item instead of line by line.
//!
//! - An item both branches have is one item when it was made once (the same `created_at` and `created_by`): the
//!   version further on wins (injected is final; else the one changed last, `updated_at`, ours on a tie), and two
//!   injections keep every task they link.
//! - An item one branch dropped (archived it, or unarchived it from the archive) and the other left as the base had it
//!   stays dropped; one the other branch changed meanwhile is kept.
//! - The same number given to two different items (each branch added `IN-12`): ours keeps it, theirs takes the next
//!   free one and keeps the old number as `renumbered_from`, so the user can tell (a task made from it on that branch
//!   still names the old number). As the tasks' renumbering, it is no conflict: the merge goes on.
//! - `next` is past every item kept.

use atm_common::inbox::{INBOX_VERSION, InboxState, item_number, reply_number};
use atm_common::{ItemId, ReplyId};
use serde_json::{Map, Value, json};

/// The next free number of a version git handed over, which may be no inbox atm would read: its `next`, or past
/// every item's.
fn next_number(doc: &Value) -> u64 {
    let stored = doc.get("next").and_then(Value::as_u64).unwrap_or(1);
    let past = items(doc)
        .iter()
        .filter_map(|i| item_number(&id(i)))
        .max()
        .map_or(1, |n| n + 1);
    stored.max(past).max(1)
}

fn items(doc: &Value) -> Vec<Map<String, Value>> {
    doc.get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .cloned()
        .collect()
}

fn id(item: &Map<String, Value>) -> String {
    item.get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_uppercase()
}

fn find<'a>(list: &'a [Map<String, Value>], key: &str) -> Option<&'a Map<String, Value>> {
    list.iter().find(|i| id(i) == key)
}

/// Whether two items with one number are one item: made at the same time by the same person
fn same_item(a: &Map<String, Value>, b: &Map<String, Value>) -> bool {
    a.get("created_at") == b.get("created_at") && a.get("created_by") == b.get("created_by")
}

fn text(item: &Map<String, Value>, key: &str) -> String {
    item.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// One item as both branches changed it, with both branches' replies (ATM-810)
fn combined(ours: &Map<String, Value>, theirs: &Map<String, Value>) -> Map<String, Value> {
    if ours == theirs {
        return ours.clone();
    }
    let mut merged = chosen(ours, theirs);
    if let Some(replies) = merged_replies(ours, theirs) {
        merged.insert("replies".into(), replies);
    }
    merged
}

/// An item's thread as both branches have it: every reply of either, by ID, ours first. A reply both added with one
/// ID but different content (each replied at once) is both: theirs takes the next free ID, as items do. None when
/// neither has a reply.
fn merged_replies(ours: &Map<String, Value>, theirs: &Map<String, Value>) -> Option<Value> {
    let list = |i: &Map<String, Value>| {
        i.get("replies")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let (our_replies, their_replies) = (list(ours), list(theirs));
    if our_replies.is_empty() && their_replies.is_empty() {
        return None;
    }
    let reply_key = |r: &Value| {
        r.get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let mut merged = our_replies.clone();
    let mut later: Vec<Value> = Vec::new();
    for reply in their_replies {
        match merged.iter().find(|r| reply_key(r) == reply_key(&reply)) {
            Some(same) if *same == reply => {}
            Some(_) => later.push(reply),
            None => merged.push(reply),
        }
    }
    let next = merged
        .iter()
        .filter_map(|r| r.get("id").and_then(Value::as_str).and_then(reply_number))
        .max()
        .map_or(1, |n| n + 1);
    for (number, mut reply) in (next..).zip(later) {
        reply["id"] = json!(ReplyId::numbered(number));
        merged.push(reply);
    }
    // Oldest first, as written
    merged.sort_by(|a, b| {
        let at = |r: &Value| {
            r.get("at")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        at(a).cmp(&at(b))
    });
    Some(Value::Array(merged))
}

/// Which branch's version of one item is taken (its replies are both branches', [`merged_replies`])
fn chosen(ours: &Map<String, Value>, theirs: &Map<String, Value>) -> Map<String, Value> {
    let injected = |i: &Map<String, Value>| text(i, "state") == InboxState::Injected.as_str();
    match (injected(ours), injected(theirs)) {
        (true, true) => {
            let mut merged = if text(theirs, "decided_at") > text(ours, "decided_at") {
                theirs.clone()
            } else {
                ours.clone()
            };
            let mut tasks: Vec<Value> = Vec::new();
            for task in [ours, theirs].iter().flat_map(|i| {
                i.get("tasks")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
            }) {
                if !tasks.contains(&task) {
                    tasks.push(task);
                }
            }
            merged.insert("tasks".into(), Value::Array(tasks));
            merged
        }
        (true, false) => ours.clone(),
        (false, true) => theirs.clone(),
        (false, false) => {
            if text(theirs, "updated_at") > text(ours, "updated_at") {
                theirs.clone()
            } else {
                ours.clone()
            }
        }
    }
}

/// The three versions of an inbox document merged item by item, and what the merge decided that the user may want to
/// know (a number given again), in words: none of it a conflict.
#[must_use]
pub fn merge_inbox(base: &Value, ours: &Value, theirs: &Value) -> (Value, Vec<String>) {
    let (base_items, our_items, their_items) = (items(base), items(ours), items(theirs));
    let mut merged: Vec<Map<String, Value>> = Vec::new();
    let mut moved: Vec<Map<String, Value>> = Vec::new();
    let mut notes = Vec::new();
    for item in &our_items {
        let key = id(item);
        match find(&their_items, &key) {
            Some(their) if same_item(item, their) => merged.push(combined(item, their)),
            Some(their) => {
                merged.push(item.clone());
                moved.push(their.clone());
            }
            // Dropped on theirs: stays dropped unless ours changed it meanwhile
            None => {
                if find(&base_items, &key) != Some(item) {
                    merged.push(item.clone());
                }
            }
        }
    }
    for item in &their_items {
        let key = id(item);
        if find(&our_items, &key).is_some() {
            continue;
        }
        if find(&base_items, &key) != Some(item) {
            merged.push(item.clone());
        }
    }
    // The numbers given again: each its next free one, past everything both branches and the base hold
    let mut next = [base, ours, theirs]
        .iter()
        .map(|d| next_number(d))
        .max()
        .unwrap_or(1);
    for mut item in moved {
        let old = text(&item, "id");
        let new = ItemId::numbered(next).to_string();
        next += 1;
        notes.push(format!(
            "{old} was added on both branches: theirs is now {new}"
        ));
        item.insert("renumbered_from".into(), Value::String(old));
        item.insert("id".into(), Value::String(new));
        merged.push(item);
    }
    merged.sort_by_key(|i| item_number(&id(i)).unwrap_or(u64::MAX));
    let mut doc = json!({"version": INBOX_VERSION, "items": merged});
    doc["next"] = json!(next_number(&doc).max(next));
    (doc, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, state: &str, updated: &str) -> Value {
        json!({
            "id": id, "text": format!("{id} text"), "state": state,
            "created_at": "2026-11-24T09:00:00Z", "created_by": "Hakan", "updated_at": updated,
        })
    }
    fn doc(items: &[Value]) -> Value {
        json!({"version": 1, "next": 1, "items": items})
    }
    fn ids(doc: &Value) -> Vec<String> {
        items(doc).iter().map(|i| text(i, "id")).collect()
    }

    #[test]
    fn items_added_on_either_branch_are_both_kept_and_next_is_past_them() {
        let base = doc(&[item("IN-1", "created", "a")]);
        let ours = doc(&[item("IN-1", "created", "a"), item("IN-2", "created", "a")]);
        let theirs = doc(&[item("IN-1", "created", "a")]);
        let (merged, notes) = merge_inbox(&base, &ours, &theirs);
        assert_eq!(ids(&merged), ["IN-1", "IN-2"]);
        assert_eq!(merged["next"], 3);
        assert_eq!(notes, Vec::<String>::new());
    }

    #[test]
    fn one_number_for_two_items_ours_keeps_it_and_theirs_takes_the_next_free_one() {
        let base = doc(&[]);
        let ours = doc(&[item("IN-1", "created", "a")]);
        let mut other = item("IN-1", "created", "a");
        other["created_by"] = json!("Ana");
        let theirs = doc(&[other]);
        let (merged, notes) = merge_inbox(&base, &ours, &theirs);
        assert_eq!(ids(&merged), ["IN-1", "IN-2"]);
        assert_eq!(merged["items"][1]["created_by"], "Ana");
        assert_eq!(merged["items"][1]["renumbered_from"], "IN-1");
        assert!(
            merged["items"][0].get("renumbered_from").is_none(),
            "ours kept its number"
        );
        assert_eq!(merged["next"], 3);
        assert_eq!(
            notes,
            ["IN-1 was added on both branches: theirs is now IN-2"]
        );
    }

    #[test]
    fn one_item_changed_on_both_the_later_change_wins_and_an_injection_is_final() {
        let base = doc(&[item("IN-1", "created", "a")]);
        let (merged, _) = merge_inbox(
            &base,
            &doc(&[item("IN-1", "discarded", "b")]),
            &doc(&[item("IN-1", "created", "c")]),
        );
        assert_eq!(merged["items"][0]["state"], "created", "changed later");
        let mut injected = item("IN-1", "injected", "a");
        injected["tasks"] = json!(["ATM-1"]);
        let (merged, _) = merge_inbox(
            &base,
            &doc(&[item("IN-1", "discarded", "z")]),
            &doc(&[injected]),
        );
        assert_eq!(
            merged["items"][0]["state"], "injected",
            "final, whatever came later"
        );
    }

    #[test]
    fn injected_on_both_keeps_every_task_it_was_made_into() {
        let mut ours = item("IN-1", "injected", "a");
        ours["tasks"] = json!(["ATM-1", "ATM-2"]);
        ours["decided_at"] = json!("2026-11-24T10:00:00Z");
        let mut theirs = item("IN-1", "injected", "a");
        theirs["tasks"] = json!(["ATM-3", "ATM-1"]);
        theirs["decided_at"] = json!("2026-11-24T11:00:00Z");
        let (merged, _) = merge_inbox(&doc(&[]), &doc(&[ours]), &doc(&[theirs]));
        assert_eq!(
            merged["items"][0]["tasks"],
            json!(["ATM-1", "ATM-2", "ATM-3"])
        );
        assert_eq!(merged["items"][0]["decided_at"], "2026-11-24T11:00:00Z");
    }

    #[test]
    fn an_item_dropped_on_one_branch_stays_dropped_unless_the_other_changed_it() {
        let base = doc(&[
            item("IN-1", "discarded", "a"),
            item("IN-2", "discarded", "a"),
        ]);
        // Theirs archived both; ours restored IN-2 meanwhile
        let ours = doc(&[item("IN-1", "discarded", "a"), item("IN-2", "created", "b")]);
        let theirs = doc(&[]);
        let (merged, _) = merge_inbox(&base, &ours, &theirs);
        assert_eq!(ids(&merged), ["IN-2"]);
        // The other way around
        let (merged, _) = merge_inbox(&base, &theirs, &ours);
        assert_eq!(ids(&merged), ["IN-2"]);
    }

    /// ATM-810: an item's replies are both branches', by ID; one ID given to two replies keeps both, theirs renumbered
    #[test]
    fn replies_on_both_branches_are_all_kept_and_one_id_twice_takes_the_next() {
        let reply = |id: &str, by: &str, at: &str| json!({"id": id, "kind": "note", "by": by, "at": at, "body": by});
        let with = |updated: &str, replies: Value| {
            let mut i = item("IN-1", "created", updated);
            i["replies"] = replies;
            i
        };
        let base = doc(&[with(
            "a",
            json!([reply("r1", "Hakan", "2026-11-24T10:00:00Z")]),
        )]);
        let ours = doc(&[with(
            "b",
            json!([
                reply("r1", "Hakan", "2026-11-24T10:00:00Z"),
                reply("r2", "claude", "2026-11-24T11:00:00Z")
            ]),
        )]);
        let theirs = doc(&[with(
            "c",
            json!([
                reply("r1", "Hakan", "2026-11-24T10:00:00Z"),
                reply("r2", "Ana", "2026-11-24T12:00:00Z")
            ]),
        )]);
        let (merged, _) = merge_inbox(&base, &ours, &theirs);
        let replies = merged["items"][0]["replies"].as_array().unwrap();
        let summary: Vec<(String, String)> = replies
            .iter()
            .map(|r| (text_of(r, "id"), text_of(r, "by")))
            .collect();
        assert_eq!(
            summary,
            [
                ("r1".into(), "Hakan".into()),
                ("r2".into(), "claude".into()),
                ("r3".into(), "Ana".into())
            ]
        );
        // A reply only one branch added is kept, whichever version of the item wins
        let theirs = doc(&[with(
            "z",
            json!([reply("r1", "Hakan", "2026-11-24T10:00:00Z")]),
        )]);
        let (merged, _) = merge_inbox(&base, &ours, &theirs);
        assert_eq!(
            merged["items"][0]["updated_at"], "z",
            "the later change wins"
        );
        assert_eq!(merged["items"][0]["replies"].as_array().unwrap().len(), 2);
    }

    /// The mirror cases: a reply only theirs added, an injection only ours made, and both injected, ours decided later
    #[test]
    fn ours_and_theirs_count_alike() {
        let mut theirs = item("IN-1", "created", "a");
        theirs["replies"] = json!([{"id": "r1", "at": "2026-11-24T10:00:00Z"}]);
        let (merged, _) = merge_inbox(
            &doc(&[]),
            &doc(&[item("IN-1", "created", "a")]),
            &doc(&[theirs]),
        );
        assert_eq!(merged["items"][0]["replies"][0]["id"], "r1");
        let mut injected = item("IN-1", "injected", "a");
        injected["decided_at"] = json!("2026-11-24T12:00:00Z");
        let (merged, _) = merge_inbox(
            &doc(&[]),
            &doc(std::slice::from_ref(&injected)),
            &doc(&[item("IN-1", "discarded", "z")]),
        );
        assert_eq!(merged["items"][0]["state"], "injected");
        let mut earlier = item("IN-1", "injected", "b");
        earlier["decided_at"] = json!("2026-11-24T11:00:00Z");
        let (merged, _) = merge_inbox(&doc(&[]), &doc(&[injected]), &doc(&[earlier]));
        assert_eq!(merged["items"][0]["decided_at"], "2026-11-24T12:00:00Z");
    }

    fn text_of(value: &Value, key: &str) -> String {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn the_same_change_on_both_is_one_change_and_ids_compare_in_any_case() {
        let base = doc(&[item("IN-1", "created", "a")]);
        let mut lower = item("in-1", "discarded", "b");
        lower["id"] = json!("in-1");
        let (merged, notes) = merge_inbox(
            &base,
            &doc(&[item("IN-1", "discarded", "b")]),
            &doc(&[lower]),
        );
        assert_eq!(merged["items"].as_array().unwrap().len(), 1);
        assert_eq!(notes, Vec::<String>::new());
    }
}
