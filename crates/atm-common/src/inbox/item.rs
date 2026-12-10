//! One item of the inbox (docs/inbox-design.md §2–§3): what someone noted for later, open until it is discarded with a
//! reason or injected into the tasks made from it, with the thread of replies under it (docs/inbox-replies-design.md).
//! An [`InboxItem`] is one the inbox checked, so it has an `IN-<n>` ID and a state atm knows; it owns its stored
//! object, and what this atm doesn't know of it is kept as it is.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use super::{
    InboxState, ReplyKind, ThreadReply, item_id, item_key, item_number, reply_id, reply_number,
};
use crate::Instant;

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
        let mut stored = json!({
            "id": self.id, "kind": self.kind.as_str(),
            "by": self.by, "at": self.at, "body": self.body,
        });
        if let Some(question) = &self.answers {
            stored["answers"] = json!(question);
        }
        if let Some(project) = &self.from_project {
            stored["from_project"] = json!(project);
        }
        stored
    }
}

impl Serialize for InboxReply {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

/// An inbox item as the inbox checked it, kept as the file has it.
#[derive(Debug, Clone, PartialEq)]
pub struct InboxItem {
    fields: Map<String, Value>,
}

impl InboxItem {
    /// The item a checked entry of the inbox is: the inbox's to make, once the entry passed its checks.
    pub(crate) fn checked(fields: Map<String, Value>) -> Self {
        Self { fields }
    }

    /// A new, open item number `number`: `text` as `by` noted it at `at`; `from` the project it comes from, when that
    /// isn't the inbox's own (ATM-772).
    #[must_use]
    pub fn new(number: u64, text: &str, by: &str, at: Instant, from: Option<&str>) -> Self {
        let mut fields = Map::new();
        fields.insert("id".into(), json!(item_id(number)));
        fields.insert("text".into(), json!(text));
        fields.insert("state".into(), json!(InboxState::Created.as_str()));
        fields.insert("created_at".into(), json!(at));
        fields.insert("created_by".into(), json!(by));
        fields.insert("updated_at".into(), json!(at));
        if let Some(from) = from {
            fields.insert("from_project".into(), json!(from));
        }
        Self { fields }
    }

    fn text_field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).and_then(Value::as_str)
    }

    fn set(&mut self, name: &str, value: Value) {
        self.fields.insert(name.into(), value);
    }

    /// Its ID in its project, as the file keeps it: `IN-12`.
    #[must_use]
    pub fn id(&self) -> &str {
        self.text_field("id").unwrap_or_default()
    }

    /// The number its ID names.
    #[must_use]
    pub fn number(&self) -> u64 {
        item_number(self.id()).unwrap_or(0)
    }

    /// Where it is: open, discarded or injected.
    #[must_use]
    pub fn state(&self) -> InboxState {
        self.text_field("state")
            .and_then(InboxState::parse)
            .unwrap_or(InboxState::Created)
    }

    /// What was noted.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text_field("text").unwrap_or_default()
    }

    /// Why it was discarded.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.text_field("reason")
    }

    /// Who discarded or injected it.
    #[must_use]
    pub fn decided_by(&self) -> Option<&str> {
        self.text_field("decided_by")
    }

    /// Its thread as it reads now, oldest first: each reply, a question with whether it is still open.
    #[must_use]
    pub fn thread(&self) -> Vec<ThreadReply> {
        let open = self.open_questions();
        self.replies()
            .iter()
            .map(|reply| {
                let text = |name: &str| reply.get(name).and_then(Value::as_str);
                let id = text("id").unwrap_or_default();
                ThreadReply {
                    id: id.to_string(),
                    kind: text("kind").and_then(ReplyKind::parse),
                    by: text("by").unwrap_or_default().to_string(),
                    at: text("at").and_then(Instant::parse),
                    body: text("body").unwrap_or_default().to_string(),
                    answers: text("answers").map(String::from),
                    from_project: text("from_project").map(String::from),
                    open: open.iter().any(|o| o == id),
                }
            })
            .collect()
    }

    /// When it was noted; none when the file's stamp isn't a time.
    #[must_use]
    pub fn created_at(&self) -> Option<Instant> {
        self.text_field("created_at").and_then(Instant::parse)
    }

    /// Who noted it.
    #[must_use]
    pub fn created_by(&self) -> Option<&str> {
        self.text_field("created_by")
    }

    /// The project it came from, when that isn't the inbox's own.
    #[must_use]
    pub fn from_project(&self) -> Option<&str> {
        self.text_field("from_project")
    }

    /// When it was discarded or injected; none when the file's stamp isn't a time.
    #[must_use]
    pub fn decided_at(&self) -> Option<Instant> {
        self.text_field("decided_at").and_then(Instant::parse)
    }

    /// The keys of the tasks it became, once injected.
    pub fn tasks(&self) -> impl Iterator<Item = &str> {
        self.fields
            .get("tasks")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    fn replies(&self) -> &[Value] {
        self.fields
            .get("replies")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// How many replies its thread has.
    #[must_use]
    pub fn reply_count(&self) -> usize {
        self.replies().len()
    }

    /// Whether its thread has the question `id` (`r3`).
    #[must_use]
    pub fn asks(&self, id: &str) -> bool {
        self.replies().iter().any(|r| {
            r.get("id").and_then(Value::as_str) == Some(id)
                && r.get("kind").and_then(Value::as_str) == Some(ReplyKind::Question.as_str())
        })
    }

    /// The IDs of its questions no answer names yet, oldest first (derived: nothing is stored for it).
    #[must_use]
    pub fn open_questions(&self) -> Vec<String> {
        let replies = self.replies();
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

    /// Whether it waits on its requester: open, with a question no answer names yet.
    #[must_use]
    pub fn waits_on_requester(&self) -> bool {
        self.state() == InboxState::Created && !self.open_questions().is_empty()
    }

    /// Its text is `text` from now on, as `by` changed it at `at`.
    pub fn edit(&mut self, text: &str, by: &str, at: Instant) {
        self.set("text", json!(text));
        self.set("updated_at", json!(at));
        self.set("updated_by", json!(by));
    }

    /// It is discarded: not to be done, for `reason`, as `by` decided at `at`.
    pub fn discard(&mut self, reason: &str, by: &str, at: Instant) {
        self.set("state", json!(InboxState::Discarded.as_str()));
        self.set("reason", json!(reason));
        self.set("decided_at", json!(at));
        self.set("decided_by", json!(by));
        self.set("updated_at", json!(at));
    }

    /// It is open again, as `by` brought it back at `at`: its reason and its decision go.
    pub fn restore(&mut self, by: &str, at: Instant) {
        for gone in ["reason", "decided_at", "decided_by"] {
            self.fields.shift_remove(gone);
        }
        self.set("state", json!(InboxState::Created.as_str()));
        self.set("updated_at", json!(at));
        self.set("updated_by", json!(by));
    }

    /// It became the tasks `keys`, as `by` recorded at `at`: injected, for good.
    pub fn inject(&mut self, keys: &[String], by: &str, at: Instant) {
        self.set("state", json!(InboxState::Injected.as_str()));
        self.set("tasks", json!(keys));
        self.set("decided_at", json!(at));
        self.set("decided_by", json!(by));
        self.set("updated_at", json!(at));
    }

    /// `reply` goes at the end of its thread (its first, when it has none), numbered one past the thread's highest.
    /// Who may reply, and when, is the inbox's rules' to say first.
    pub fn add_reply(&mut self, reply: &NewReply) -> InboxReply {
        let number = self
            .replies()
            .iter()
            .filter_map(|r| r.get("id").and_then(Value::as_str).and_then(reply_number))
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
        let stored = added.to_value();
        match self.fields.get_mut("replies").and_then(Value::as_array_mut) {
            Some(thread) => thread.push(stored),
            None => self.set("replies", json!([stored])),
        }
        self.set("updated_at", json!(reply.at));
        added
    }

    /// The item as the file has it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.fields.clone())
    }

    /// The item as a command that changed it gives it out: as the file has it, with its name with its project's key
    /// (`key`, `ATM-IN-15`, ATM-831), which is derived and never stored.
    #[must_use]
    pub fn named(&self, project_key: Option<&str>) -> Value {
        Value::Object(self.named_fields(project_key))
    }

    fn named_fields(&self, project_key: Option<&str>) -> Map<String, Value> {
        let mut named = self.fields.clone();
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
        if let Some(replies) = served.get_mut("replies").and_then(Value::as_array_mut) {
            for reply in replies.iter_mut() {
                if reply.get("kind").and_then(Value::as_str) == Some(ReplyKind::Question.as_str()) {
                    let id = reply.get("id").and_then(Value::as_str).unwrap_or_default();
                    reply["open"] = json!(open.iter().any(|o| o == id));
                }
            }
        }
        served.insert(
            "waiting_on_requester".into(),
            json!(self.waits_on_requester()),
        );
        served.insert("open_questions".into(), json!(open));
        Value::Object(served)
    }
}

impl Serialize for InboxItem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
