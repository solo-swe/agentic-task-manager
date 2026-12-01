//! The inbox's data (docs/inbox-design.md §2, ATM-759): a project's raw input, `IN-<n>` items in
//! `.agentic-task-manager/inbox.json`, each `created`, `discarded` (with a reason) or `injected` (with the tasks made
//! from it). What no store or rule needs: the files' names, the shape of an ID, the limits, the states. The rules
//! (who may move an item, from which state) are atm-lib's `inbox`; the files, atm-db's.

use serde_json::{Value, json};

use crate::{Error, Result};

/// The inbox's file, in the task folder.
pub const INBOX_FILE: &str = "inbox.json";
/// Its archive: the decided items moved out of it (docs/inbox-design.md §4).
pub const INBOX_ARCHIVE_FILE: &str = "inbox-archive.json";
/// The file format's version.
pub const INBOX_VERSION: u64 = 1;
/// An item's text, at most (characters).
pub const MAX_TEXT: usize = 20_000;
/// A discard's reason, at most (characters), as a note is.
pub const MAX_REASON: usize = 500;
/// An item's ID prefix: `IN-12`.
const PREFIX: &str = "IN-";
/// An item's replies, at most (docs/inbox-replies-design.md §2, ATM-810).
pub const MAX_REPLIES: usize = 200;
/// A reply's ID prefix, per item: `r3`.
const REPLY_PREFIX: &str = "r";

/// What a reply on an item is (docs/inbox-replies-design.md §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplyKind {
    /// What the one triaging decided, or has in mind.
    Note,
    /// A question to the requester: open until an answer names it.
    Question,
    /// An answer to a question (its `answers`).
    Answer,
}

impl ReplyKind {
    /// Its name in the file and the commands.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Question => "question",
            Self::Answer => "answer",
        }
    }

    /// The kind named `name`, or none.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "note" => Some(Self::Note),
            "question" => Some(Self::Question),
            "answer" => Some(Self::Answer),
            _ => None,
        }
    }
}

/// The ID of an item's reply number `n`: `r3`.
#[must_use]
pub fn reply_id(n: u64) -> String {
    format!("{REPLY_PREFIX}{n}")
}

/// The number a reply ID names (`r3`), or none for anything else (`r0`, `R3`, `r`, `3`).
#[must_use]
pub fn reply_number(id: &str) -> Option<u64> {
    let rest = id.strip_prefix(REPLY_PREFIX)?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) || rest.starts_with('0') {
        return None;
    }
    rest.parse().ok()
}

/// An item's replies, oldest first; none when it has none (or they aren't a list).
#[must_use]
pub fn replies_of(item: &Value) -> &[Value] {
    item.get("replies")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The next reply number of an item: one past its highest.
#[must_use]
pub fn next_reply_number(item: &Value) -> u64 {
    replies_of(item)
        .iter()
        .filter_map(|r| r.get("id").and_then(Value::as_str).and_then(reply_number))
        .max()
        .map_or(1, |n| n + 1)
}

/// The IDs of an item's questions no answer names yet, oldest first (derived: nothing is stored for it).
#[must_use]
pub fn open_questions(item: &Value) -> Vec<String> {
    let replies = replies_of(item);
    let answered = |id: &str| {
        replies.iter().any(|r| {
            r.get("kind").and_then(Value::as_str) == Some(ReplyKind::Answer.as_str())
                && r.get("answers").and_then(Value::as_str) == Some(id)
        })
    };
    replies
        .iter()
        .filter(|r| r.get("kind").and_then(Value::as_str) == Some(ReplyKind::Question.as_str()))
        .filter_map(|r| r.get("id").and_then(Value::as_str))
        .filter(|id| !answered(id))
        .map(String::from)
        .collect()
}

/// Whether an item waits on its requester: open (created), with a question no answer names yet.
#[must_use]
pub fn waits_on_requester(item: &Value) -> bool {
    state_of(item) == Some(InboxState::Created) && !open_questions(item).is_empty()
}

/// A reply's body, trimmed, or why it can't be one: empty, or longer than [`MAX_TEXT`] characters.
///
/// # Errors
/// `Invalid`.
pub fn checked_body(body: &str) -> Result<String> {
    let body = body.trim();
    if body.is_empty() {
        return Err(Error::Invalid("a reply needs some text".into()));
    }
    let length = body.chars().count();
    if length > MAX_TEXT {
        return Err(Error::Invalid(format!(
            "a reply is at most {MAX_TEXT} characters ({length} given)"
        )));
    }
    Ok(body.to_string())
}

/// Where an item is (docs/inbox-design.md §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InboxState {
    /// Waiting to be looked at.
    Created,
    /// Not to be done, with a reason.
    Discarded,
    /// Turned into tasks, which it links: final.
    Injected,
}

impl InboxState {
    /// Its name in the file and the commands.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Discarded => "discarded",
            Self::Injected => "injected",
        }
    }

    /// The state named `name`, or none.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "created" => Some(Self::Created),
            "discarded" => Some(Self::Discarded),
            "injected" => Some(Self::Injected),
            _ => None,
        }
    }

    /// Whether it is decided (discarded or injected): only decided items are archived.
    #[must_use]
    pub fn decided(self) -> bool {
        self != Self::Created
    }
}

/// An item's state, read from it; an unknown one is none.
#[must_use]
pub fn state_of(item: &Value) -> Option<InboxState> {
    item.get("state")
        .and_then(Value::as_str)
        .and_then(InboxState::parse)
}

/// The ID of item number `n`: `IN-12`.
#[must_use]
pub fn item_id(n: u64) -> String {
    format!("{PREFIX}{n}")
}

/// The number an item ID names (`IN-12`, `in-12`), or none for anything else (`IN-0`, `IN-x`, `T-12`).
#[must_use]
pub fn item_number(id: &str) -> Option<u64> {
    let rest = id
        .get(..PREFIX.len())?
        .eq_ignore_ascii_case(PREFIX)
        .then(|| &id[PREFIX.len()..])?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) || rest.starts_with('0') {
        return None;
    }
    rest.parse().ok()
}

/// How item number `n` is named (ATM-831): with its project's key, `ATM-IN-12`, so it names one item across projects;
/// `IN-12` in a project without a key. The file keeps `IN-12` (`id`): the key is derived, as a task's is.
#[must_use]
pub fn item_key(project_key: Option<&str>, n: u64) -> String {
    match project_key.map(str::trim).filter(|k| !k.is_empty()) {
        Some(key) => format!("{key}-{PREFIX}{n}"),
        None => item_id(n),
    }
}

/// What a reference to an item names (ATM-831): `IN-12` (any case) its number in the project it is given in;
/// `ATM-IN-12` the project's key too (as written, letters and digits). None for anything else.
#[must_use]
pub fn item_reference(reference: &str) -> Option<(Option<&str>, u64)> {
    let reference = reference.trim();
    if let Some(n) = item_number(reference) {
        return Some((None, n));
    }
    // The key is before the last `-IN-` (a key has no `-`: letters and digits). Only ASCII changes case, so the index
    // is at the same `-` in both
    let upper = reference.to_ascii_uppercase();
    let split = upper.rfind("-IN-")?;
    let key = &reference[..split];
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    item_number(&reference[split + 1..]).map(|n| (Some(key), n))
}

/// An inbox with nothing in it, as a file that isn't there reads.
#[must_use]
pub fn empty_inbox() -> Value {
    json!({"version": INBOX_VERSION, "next": 1, "items": []})
}

/// The inbox document `value` is, or why not: an object with an `items` list, each item an object with an `IN-<n>`
/// `id` and a known `state`, no ID twice, and a `version` atm knows (or none, the first).
///
/// # Errors
/// `Invalid`, naming what is wrong.
pub fn check_inbox(value: &Value) -> Result<()> {
    let bad = |what: &str| Err(Error::Invalid(format!("the inbox: {what}")));
    let Some(doc) = value.as_object() else {
        return bad("not an object");
    };
    if let Some(version) = doc.get("version")
        && version.as_u64() != Some(INBOX_VERSION)
    {
        return bad(&format!("version {version}, which this atm doesn't know"));
    }
    let Some(items) = doc.get("items").and_then(Value::as_array) else {
        return bad("no list of items");
    };
    let mut seen = std::collections::HashSet::new();
    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            return bad("an item without an ID");
        };
        if item_number(id).is_none() {
            return bad(&format!("{id:?} is no item ID (IN-<n>)"));
        }
        if !seen.insert(id.to_ascii_uppercase()) {
            return bad(&format!("{id} twice"));
        }
        if state_of(item).is_none() {
            return bad(&format!(
                "{id}'s state isn't created, discarded or injected"
            ));
        }
    }
    Ok(())
}

/// The next free number: the file's `next`, or past every item's (an inbox merged or edited by hand).
#[must_use]
pub fn next_number(doc: &Value) -> u64 {
    let stored = doc.get("next").and_then(Value::as_u64).unwrap_or(1);
    let past = doc
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| i.get("id").and_then(Value::as_str).and_then(item_number))
        .max()
        .map_or(1, |n| n + 1);
    stored.max(past).max(1)
}

/// An item's text, trimmed, or why it can't be one: empty, or longer than [`MAX_TEXT`] characters.
///
/// # Errors
/// `Invalid`.
pub fn checked_text(text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::Invalid("an inbox item needs some text".into()));
    }
    let length = text.chars().count();
    if length > MAX_TEXT {
        return Err(Error::Invalid(format!(
            "an inbox item's text is at most {MAX_TEXT} characters ({length} given)"
        )));
    }
    Ok(text.to_string())
}

/// A discard's reason, trimmed, or why it can't be one: empty, or longer than [`MAX_REASON`] characters.
///
/// # Errors
/// `Invalid`.
pub fn checked_reason(reason: &str) -> Result<String> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::Invalid("a discard needs a reason".into()));
    }
    let length = reason.chars().count();
    if length > MAX_REASON {
        return Err(Error::Invalid(format!(
            "a discard's reason is at most {MAX_REASON} characters ({length} given)"
        )));
    }
    Ok(reason.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_id_is_in_and_a_number_from_one_in_any_case() {
        assert_eq!(item_id(12), "IN-12");
        for (id, n) in [("IN-12", Some(12)), ("in-3", Some(3)), ("In-1", Some(1))] {
            assert_eq!(item_number(id), n, "{id}");
        }
        for id in [
            "IN-0", "IN-012", "IN-", "IN-x", "IN-1a", "T-12", "IN12", "", "I", "IN--1", "ÍN-1",
        ] {
            assert_eq!(item_number(id), None, "{id}");
        }
    }

    /// ATM-831: an item named with its project's key, which makes it one item across projects
    #[test]
    fn an_item_is_named_with_its_projects_key() {
        assert_eq!(item_key(Some("ATM"), 15), "ATM-IN-15");
        for no_key in [None, Some(""), Some("  ")] {
            assert_eq!(item_key(no_key, 15), "IN-15");
        }
        for (reference, named) in [
            ("IN-15", Some((None, 15))),
            ("in-3", Some((None, 3))),
            ("ATM-IN-15", Some((Some("ATM"), 15))),
            ("atm-in-15", Some((Some("atm"), 15))),
            (" CMD2-IN-7 ", Some((Some("CMD2"), 7))),
        ] {
            assert_eq!(item_reference(reference), named, "{reference}");
        }
        for reference in [
            "-IN-15",
            "ATM-IN-0",
            "ATM-IN-x",
            "A-B-IN-1",
            "ATM:IN-1",
            "ATM-15",
            "ÁTM-IN-1",
            "ATM-IN-",
            "",
        ] {
            assert_eq!(item_reference(reference), None, "{reference}");
        }
    }

    #[test]
    fn states_by_name_and_which_are_decided() {
        for state in [
            InboxState::Created,
            InboxState::Discarded,
            InboxState::Injected,
        ] {
            assert_eq!(InboxState::parse(state.as_str()), Some(state));
        }
        assert_eq!(InboxState::parse("done"), None);
        assert!(!InboxState::Created.decided());
        assert!(InboxState::Discarded.decided() && InboxState::Injected.decided());
        assert_eq!(
            state_of(&json!({"state": "injected"})),
            Some(InboxState::Injected)
        );
        assert_eq!(state_of(&json!({"state": "x"})), None);
        assert_eq!(state_of(&json!({})), None);
    }

    #[test]
    fn an_inbox_document_is_checked() {
        assert!(check_inbox(&empty_inbox()).is_ok());
        assert!(check_inbox(&json!({"items": [{"id": "IN-1", "state": "created"}]})).is_ok());
        for (doc, says) in [
            (json!([]), "not an object"),
            (json!({"version": 2, "items": []}), "version 2"),
            (json!({"next": 1}), "no list of items"),
            (json!({"items": [{"state": "created"}]}), "without an ID"),
            (
                json!({"items": [{"id": "T-1", "state": "created"}]}),
                "no item ID",
            ),
            (
                json!({"items": [{"id": "IN-1", "state": "created"}, {"id": "in-1", "state": "created"}]}),
                "twice",
            ),
            (json!({"items": [{"id": "IN-1", "state": "done"}]}), "state"),
        ] {
            let error = check_inbox(&doc).unwrap_err().to_string();
            assert!(error.contains(says), "{doc}: {error}");
        }
    }

    #[test]
    fn the_next_number_is_past_every_item_and_the_files_own() {
        assert_eq!(next_number(&empty_inbox()), 1);
        assert_eq!(
            next_number(&json!({"next": 7, "items": [{"id": "IN-3"}]})),
            7
        );
        assert_eq!(
            next_number(&json!({"next": 2, "items": [{"id": "IN-9"}]})),
            10
        );
        assert_eq!(next_number(&json!({"items": []})), 1);
        assert_eq!(next_number(&json!({"next": 0})), 1);
    }

    #[test]
    fn reply_ids_kinds_and_bodies() {
        assert_eq!(reply_id(3), "r3");
        for (id, n) in [("r1", Some(1)), ("r12", Some(12))] {
            assert_eq!(reply_number(id), n, "{id}");
        }
        for id in ["r0", "r01", "r", "R3", "3", "rx", "r-1", ""] {
            assert_eq!(reply_number(id), None, "{id}");
        }
        for kind in [ReplyKind::Note, ReplyKind::Question, ReplyKind::Answer] {
            assert_eq!(ReplyKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(ReplyKind::parse("comment"), None);
        assert_eq!(checked_body("  yes \n").unwrap(), "yes");
        assert!(checked_body(" ").is_err());
        assert!(checked_body(&"x".repeat(MAX_TEXT)).is_ok());
        assert!(checked_body(&"x".repeat(MAX_TEXT + 1)).is_err());
    }

    #[test]
    fn open_questions_are_those_no_answer_names_and_an_open_item_with_one_waits() {
        let item =
            |state: &str, replies: Value| json!({"id": "IN-1", "state": state, "replies": replies});
        let thread = json!([
            {"id": "r1", "kind": "question", "body": "a?"},
            {"id": "r2", "kind": "note", "body": "n"},
            {"id": "r3", "kind": "question", "body": "b?"},
            {"id": "r4", "kind": "answer", "answers": "r1", "body": "a"},
        ]);
        let open = item("created", thread.clone());
        assert_eq!(open_questions(&open), ["r3"]);
        assert!(waits_on_requester(&open));
        assert_eq!(next_reply_number(&open), 5);
        // Decided, the question stays open but nothing waits; none asked, nothing waits
        assert!(!waits_on_requester(&item("injected", thread)));
        let quiet = json!({"id": "IN-2", "state": "created"});
        assert!(open_questions(&quiet).is_empty() && !waits_on_requester(&quiet));
        assert_eq!(next_reply_number(&quiet), 1);
        // Two answers to one question: answered once is enough
        let twice = item(
            "created",
            json!([
                {"id": "r1", "kind": "question"},
                {"id": "r2", "kind": "answer", "answers": "r1"},
                {"id": "r3", "kind": "answer", "answers": "r1"},
            ]),
        );
        assert_eq!(open_questions(&twice), Vec::<String>::new());
    }

    #[test]
    fn text_and_reason_are_trimmed_not_empty_and_within_their_limits() {
        assert_eq!(checked_text("  an idea \n").unwrap(), "an idea");
        assert!(checked_text(" \n ").is_err());
        assert!(
            checked_text(&"é".repeat(MAX_TEXT)).is_ok(),
            "the limit counts characters"
        );
        assert!(
            checked_text(&"x".repeat(MAX_TEXT + 1))
                .unwrap_err()
                .to_string()
                .contains("at most 20000")
        );
        assert_eq!(checked_reason(" a duplicate ").unwrap(), "a duplicate");
        assert!(checked_reason("").is_err());
        assert!(checked_reason(&"x".repeat(MAX_REASON)).is_ok());
        assert!(checked_reason(&"x".repeat(MAX_REASON + 1)).is_err());
    }
}
