//! The inbox's data (docs/inbox-design.md §2, ATM-759): a project's raw input, `IN-<n>` items in
//! `.agentic-task-manager/inbox.json`, each `created`, `discarded` (with a reason) or `injected` (with the tasks made
//! from it). The inbox itself ([`Inbox`]) and its items ([`InboxItem`]), read and changed by what they are; and what
//! no store or rule needs: the files' names, the shape of an ID, the limits, the states. The rules (who may move an
//! item, from which state) are atm-lib's `inbox`; the files, atm-db's.

use crate::{Error, ItemId, ProjectKey, Result};

mod item;
mod record;
mod view;

pub use item::{InboxItem, InboxReply, NewReply, issue_of, name_of};
pub use record::Inbox;
pub use view::{ChangedItem, ShownItem, TaskState, ThreadReply};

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
pub(crate) const ITEM_PREFIX: &str = "IN-";
/// An item's replies, at most (docs/inbox-replies-design.md §2, ATM-810).
pub const MAX_REPLIES: usize = 200;
/// A reply's ID prefix, per item: `r3`.
pub(crate) const REPLY_PREFIX: &str = "r";

/// What a reply on an item is (docs/inbox-replies-design.md §1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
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

/// The number a reply ID names (`r3`), or none for anything else (`r0`, `R3`, `r`, `3`).
#[must_use]
pub fn reply_number(id: &str) -> Option<u64> {
    let rest = id.strip_prefix(REPLY_PREFIX)?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) || rest.starts_with('0') {
        return None;
    }
    rest.parse().ok()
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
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

/// The number an item ID names (`IN-12`, `in-12`), or none for anything else (`IN-0`, `IN-x`, `T-12`).
#[must_use]
pub fn item_number(id: &str) -> Option<u64> {
    let rest = id
        .get(..ITEM_PREFIX.len())?
        .eq_ignore_ascii_case(ITEM_PREFIX)
        .then(|| &id[ITEM_PREFIX.len()..])?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) || rest.starts_with('0') {
        return None;
    }
    rest.parse().ok()
}

/// How item number `n` is named (ATM-831): with its project's key, `ATM-IN-12`, so it names one item across projects;
/// `IN-12` in a project without a key. The file keeps `IN-12` (`id`): the key is derived, as a task's is.
#[must_use]
pub fn item_key(project_key: Option<&ProjectKey>, n: u64) -> String {
    match project_key {
        Some(key) => format!("{}-{ITEM_PREFIX}{n}", key.as_str()),
        None => ItemId::numbered(n).to_string(),
    }
}

/// What a person's reference to an inbox item names (ATM-831): `IN-12` (any case), its number in the project it is
/// given in; `ATM-IN-12`, the project's key too (as written).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReference {
    /// The project's key, when the reference names one.
    pub key: Option<ProjectKey>,
    /// The item's number.
    pub number: u64,
}

impl ItemReference {
    /// The item `reference` names, or none for anything else (a key that can't be a project's too).
    #[must_use]
    pub fn parse(reference: &str) -> Option<Self> {
        let reference = reference.trim();
        if let Some(number) = item_number(reference) {
            return Some(Self { key: None, number });
        }
        // The key is before the last `-IN-` (a key has no `-`: letters and digits). Only ASCII changes case, so the
        // index is at the same `-` in both
        let upper = reference.to_ascii_uppercase();
        let split = upper.rfind("-IN-")?;
        let key = ProjectKey::parse(&reference[..split]).ok()?;
        item_number(&reference[split + 1..]).map(|number| Self {
            key: Some(key),
            number,
        })
    }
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
        assert_eq!(ItemId::numbered(12), "IN-12");
        assert_eq!(ItemId::parse("in-12").unwrap().number(), 12);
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
        let atm = ProjectKey::parse("ATM").unwrap();
        assert_eq!(item_key(Some(&atm), 15), "ATM-IN-15");
        assert_eq!(item_key(None, 15), "IN-15");
        for (reference, key, number) in [
            ("IN-15", None, 15),
            ("in-3", None, 3),
            ("ATM-IN-15", Some("ATM"), 15),
            ("atm-in-15", Some("atm"), 15),
            (" CMD2-IN-7 ", Some("CMD2"), 7),
        ] {
            let named = ItemReference::parse(reference).unwrap();
            assert_eq!(
                (named.key.as_ref().map(ProjectKey::as_str), named.number),
                (key, number),
                "{reference}"
            );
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
            // a key no project can have
            "AB-IN-1",
            "ABCDEFG-IN-1",
        ] {
            assert_eq!(ItemReference::parse(reference), None, "{reference}");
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
    }

    #[test]
    fn reply_ids_kinds_and_bodies() {
        assert_eq!(crate::ReplyId::numbered(3), "r3");
        assert_eq!(crate::ReplyId::parse("r12").unwrap().number(), 12);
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
