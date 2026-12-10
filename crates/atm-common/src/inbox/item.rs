//! One item of the inbox (docs/inbox-design.md §2–§3): what someone noted for later, open until it is discarded with a
//! reason or injected into the tasks made from it, with the thread of replies under it (docs/inbox-replies-design.md).
//! An [`InboxItem`] is one the inbox checked, so it has an `IN-<n>` ID and a state atm knows; read leniently
//! ([`crate::stored`]), it is written back as the file had it, what this atm doesn't know of it kept.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, json};

use super::{
    InboxState, ReplyKind, ThreadReply, item_id, item_key, item_number, reply_id, reply_number,
};
use crate::Instant;
use crate::stored::{StoredLayout, lenient, lenient_list, stored_record};

/// A reply to add to an item's thread: what it is, who wrote it and when, and what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewReply<'a> {
    pub kind: ReplyKind,
    pub by: &'a str,
    pub at: Instant,
    pub body: &'a str,
    /// The question an answer answers (`r3`).
    pub answers: Option<&'a str>,
    /// The project it comes from, when that isn't the item's own.
    pub from_project: Option<&'a str>,
}

/// A reply as an item's thread stores it, once added: never changed after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxReply {
    /// Its ID in the thread: `r3`.
    pub id: String,
    pub kind: ReplyKind,
    pub by: String,
    pub at: Instant,
    pub body: String,
    /// The question an answer answers.
    pub answers: Option<String>,
    /// The project it came from, when that isn't the item's own.
    pub from_project: Option<String>,
}

impl InboxReply {
    /// The reply as the file keeps it and atm serves it: `answers` and `from_project` only when it has them.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(ReplyRecord::of(self).to_stored())
    }
}

impl Serialize for InboxReply {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

/// A reply as the thread's file has it, each field read leniently: one written elsewhere may lack any of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
struct ReplyRecord {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    id: Option<String>,
    /// None for a kind this atm doesn't know.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    kind: Option<ReplyKind>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    by: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    body: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    answers: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    from_project: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(ReplyRecord, Serialize);

impl ReplyRecord {
    fn of(reply: &InboxReply) -> Self {
        Self {
            id: Some(reply.id.clone()),
            kind: Some(reply.kind),
            by: Some(reply.by.clone()),
            at: Some(reply.at),
            body: Some(reply.body.clone()),
            answers: reply.answers.clone(),
            from_project: reply.from_project.clone(),
            layout: StoredLayout::default(),
        }
    }

    fn is(&self, kind: ReplyKind) -> bool {
        self.kind == Some(kind)
    }
}

/// An inbox item as the inbox checked it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct InboxItem {
    /// `IN-12`, as the file keeps it (any case).
    id: String,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    text: Option<String>,
    state: InboxState,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    created_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    created_by: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    updated_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    from_project: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    updated_by: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    reason: Option<String>,
    /// The keys of the tasks it became.
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    tasks: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    decided_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    decided_by: Option<String>,
    /// Each of the thread's entries, one that isn't a reply object read as a reply with no fields.
    #[serde(
        default,
        deserialize_with = "lenient_replies",
        skip_serializing_if = "Option::is_none"
    )]
    replies: Option<Vec<ReplyRecord>>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(InboxItem, Serialize);

/// A thread as stored: every entry a reply, one that isn't an object one with no fields; none when it isn't a list.
fn lenient_replies<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<ReplyRecord>>, D::Error> {
    let Value::Array(entries) = Value::deserialize(deserializer)? else {
        return Ok(None);
    };
    Ok(Some(
        entries
            .into_iter()
            .map(|entry| match entry {
                Value::Object(fields) => ReplyRecord::of_stored(fields),
                _ => ReplyRecord::of_stored(Map::new()),
            })
            .collect::<serde_json::Result<_>>()
            .map_err(D::Error::custom)?,
    ))
}

impl InboxItem {
    /// A new, open item number `number`: `text` as `by` noted it at `at`; `from` the project it comes from, when that
    /// isn't the inbox's own (ATM-772).
    #[must_use]
    pub fn new(number: u64, text: &str, by: &str, at: Instant, from: Option<&str>) -> Self {
        Self {
            id: item_id(number),
            text: Some(text.to_string()),
            state: InboxState::Created,
            created_at: Some(at),
            created_by: Some(by.to_string()),
            updated_at: Some(at),
            from_project: from.map(String::from),
            updated_by: None,
            reason: None,
            tasks: None,
            decided_at: None,
            decided_by: None,
            replies: None,
            layout: StoredLayout::default(),
        }
    }

    /// Its ID in its project, as the file keeps it: `IN-12`.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The number its ID names.
    #[must_use]
    pub fn number(&self) -> u64 {
        item_number(&self.id).unwrap_or(0)
    }

    /// Where it is: open, discarded or injected.
    #[must_use]
    pub fn state(&self) -> InboxState {
        self.state
    }

    /// What was noted.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text.as_deref().unwrap_or_default()
    }

    /// Why it was discarded.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// Who discarded or injected it.
    #[must_use]
    pub fn decided_by(&self) -> Option<&str> {
        self.decided_by.as_deref()
    }

    /// Its thread as it reads now, oldest first: each reply, a question with whether it is still open.
    #[must_use]
    pub fn thread(&self) -> Vec<ThreadReply> {
        let open = self.open_questions();
        self.replies()
            .iter()
            .map(|reply| {
                let id = reply.id.clone().unwrap_or_default();
                ThreadReply {
                    open: open.contains(&id),
                    id,
                    kind: reply.kind,
                    by: reply.by.clone().unwrap_or_default(),
                    at: reply.at,
                    body: reply.body.clone().unwrap_or_default(),
                    answers: reply.answers.clone(),
                    from_project: reply.from_project.clone(),
                }
            })
            .collect()
    }

    /// When it was noted; none when the file's stamp isn't a time.
    #[must_use]
    pub fn created_at(&self) -> Option<Instant> {
        self.created_at
    }

    /// Who noted it.
    #[must_use]
    pub fn created_by(&self) -> Option<&str> {
        self.created_by.as_deref()
    }

    /// The project it came from, when that isn't the inbox's own.
    #[must_use]
    pub fn from_project(&self) -> Option<&str> {
        self.from_project.as_deref()
    }

    /// When it was discarded or injected; none when the file's stamp isn't a time.
    #[must_use]
    pub fn decided_at(&self) -> Option<Instant> {
        self.decided_at
    }

    /// The keys of the tasks it became, once injected.
    pub fn tasks(&self) -> impl Iterator<Item = &str> {
        self.tasks.iter().flatten().map(String::as_str)
    }

    fn replies(&self) -> &[ReplyRecord] {
        self.replies.as_deref().unwrap_or_default()
    }

    /// How many replies its thread has.
    #[must_use]
    pub fn reply_count(&self) -> usize {
        self.replies().len()
    }

    /// Whether its thread has the question `id` (`r3`).
    #[must_use]
    pub fn asks(&self, id: &str) -> bool {
        self.replies()
            .iter()
            .any(|r| r.id.as_deref() == Some(id) && r.is(ReplyKind::Question))
    }

    /// The IDs of its questions no answer names yet, oldest first (derived: nothing is stored for it).
    #[must_use]
    pub fn open_questions(&self) -> Vec<String> {
        let replies = self.replies();
        let answered = |id: &str| {
            replies
                .iter()
                .any(|r| r.is(ReplyKind::Answer) && r.answers.as_deref() == Some(id))
        };
        replies
            .iter()
            .filter(|r| r.is(ReplyKind::Question))
            .filter_map(|r| r.id.as_deref())
            .filter(|id| !answered(id))
            .map(String::from)
            .collect()
    }

    /// Whether it waits on its requester: open, with a question no answer names yet.
    #[must_use]
    pub fn waits_on_requester(&self) -> bool {
        self.state() == InboxState::Created && !self.open_questions().is_empty()
    }

    /// Its text is `text` from now on, as `by` changed it at `at`.
    pub fn edit(&mut self, text: &str, by: &str, at: Instant) {
        self.text = Some(text.to_string());
        self.updated_at = Some(at);
        self.updated_by = Some(by.to_string());
    }

    /// It is discarded: not to be done, for `reason`, as `by` decided at `at`.
    pub fn discard(&mut self, reason: &str, by: &str, at: Instant) {
        self.state = InboxState::Discarded;
        self.reason = Some(reason.to_string());
        self.decided_at = Some(at);
        self.decided_by = Some(by.to_string());
        self.updated_at = Some(at);
    }

    /// It is open again, as `by` brought it back at `at`: its reason and its decision go.
    pub fn restore(&mut self, by: &str, at: Instant) {
        (self.reason, self.decided_at, self.decided_by) = (None, None, None);
        for gone in ["reason", "decided_at", "decided_by"] {
            self.layout.forget(gone);
        }
        self.state = InboxState::Created;
        self.updated_at = Some(at);
        self.updated_by = Some(by.to_string());
    }

    /// It became the tasks `keys`, as `by` recorded at `at`: injected, for good.
    pub fn inject(&mut self, keys: &[String], by: &str, at: Instant) {
        self.state = InboxState::Injected;
        self.tasks = Some(keys.to_vec());
        self.decided_at = Some(at);
        self.decided_by = Some(by.to_string());
        self.updated_at = Some(at);
    }

    /// `reply` goes at the end of its thread (its first, when it has none), numbered one past the thread's highest.
    /// Who may reply, and when, is the inbox's rules' to say first.
    pub fn add_reply(&mut self, reply: &NewReply) -> InboxReply {
        let number = self
            .replies()
            .iter()
            .filter_map(|r| r.id.as_deref().and_then(reply_number))
            .max()
            .map_or(1, |n| n + 1);
        let added = InboxReply {
            id: reply_id(number),
            kind: reply.kind,
            by: reply.by.to_string(),
            at: reply.at,
            body: reply.body.to_string(),
            answers: reply.answers.map(String::from),
            from_project: reply.from_project.map(String::from),
        };
        self.replies
            .get_or_insert_with(Vec::new)
            .push(ReplyRecord::of(&added));
        self.updated_at = Some(reply.at);
        added
    }

    /// The item as the file has it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.to_stored())
    }

    /// The item as a command that changed it gives it out: as the file has it, with its name with its project's key
    /// (`key`, `ATM-IN-15`, ATM-831), which is derived and never stored.
    #[must_use]
    pub fn named(&self, project_key: Option<&str>) -> Value {
        Value::Object(self.named_fields(project_key))
    }

    fn named_fields(&self, project_key: Option<&str>) -> Map<String, Value> {
        let mut named = self.to_stored();
        named.insert("key".into(), json!(item_key(project_key, self.number())));
        named
    }

    /// The item for where atm lists and shows it, none of it stored: named ([`InboxItem::named`]), with what each
    /// task it became is now when the caller read that (`task_states`, ATM-773), and where its thread stands
    /// (ATM-810): each question's `open`, the item's `open_questions` and `waiting_on_requester`.
    #[must_use]
    pub fn served(&self, project_key: Option<&str>, task_states: Option<Vec<Value>>) -> Value {
        let mut served = self.named_fields(project_key);
        if let Some(states) = task_states {
            served.insert("task_states".into(), Value::Array(states));
        }
        let open = self.open_questions();
        if let Some(replies) = served.get_mut("replies")
            && self.replies.is_some()
        {
            *replies = self
                .replies()
                .iter()
                .map(|reply| {
                    let mut shown = reply.to_stored();
                    if reply.is(ReplyKind::Question) {
                        let id = reply.id.as_deref().unwrap_or_default();
                        shown.insert("open".into(), json!(open.iter().any(|o| o == id)));
                    }
                    Value::Object(shown)
                })
                .collect();
        }
        served.insert(
            "waiting_on_requester".into(),
            json!(self.waits_on_requester()),
        );
        served.insert("open_questions".into(), json!(open));
        Value::Object(served)
    }
}

#[cfg(test)]
mod tests;
