//! One item of the inbox (docs/inbox-design.md §2–§3): what someone noted for later, open until it is discarded with a
//! reason or injected into the tasks made from it, with the thread of replies under it (docs/inbox-replies-design.md).
//! An [`InboxItem`] is one the inbox checked, so it has an `IN-<n>` ID and a state atm knows; read leniently
//! ([`crate::json_record`]), it is written back as the file had it, what this atm doesn't know of it kept.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{InboxState, ReplyKind, ThreadReply};

mod as_task;

use crate::json_record::{Layout, json_record, lenient, lenient_each, lenient_list};
use crate::{Actor, Instant, ItemId, MalformedField, ProjectReference, ReplyId, TaskHandle};
pub use as_task::{issue_of, name_of};

/// A reply to add to an item's thread: what it is, who wrote it and when, and what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewReply<'a> {
    pub kind: ReplyKind,
    pub by: &'a Actor,
    pub at: Instant,
    pub body: &'a str,
    /// The question an answer answers (`r3`).
    pub answers: Option<&'a ReplyId>,
    /// The project it comes from, when that isn't the item's own.
    pub from_project: Option<&'a ProjectReference>,
}

/// A reply as an item's thread stores it, once added: never changed after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxReply {
    /// Its ID in the thread: `r3`.
    pub id: ReplyId,
    pub kind: ReplyKind,
    pub by: Actor,
    pub at: Instant,
    pub body: String,
    /// The question an answer answers.
    pub answers: Option<ReplyId>,
    /// The project it came from, when that isn't the item's own.
    pub from_project: Option<ProjectReference>,
}

/// The reply as the file keeps it and atm serves it: `answers` and `from_project` only when it has them.
impl Serialize for InboxReply {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ReplyRecord::of(self).serialize(serializer)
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
    id: Option<ReplyId>,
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
    by: Option<Actor>,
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
    answers: Option<ReplyId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    from_project: Option<ProjectReference>,
    /// For a question where the item is shown: whether no answer names it yet. Derived, never stored.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    open: Option<bool>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(ReplyRecord, Serialize);

/// A reply's TypeScript type, as atm writes it: each field when it has it, a question's `open` where it is shown.
#[derive(Serialize, specta::Type)]
#[serde(rename = "InboxReply")]
struct ServedReply {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReplyId)]
    id: Option<ReplyId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReplyKind)]
    kind: Option<ReplyKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Actor)]
    by: Option<Actor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReplyId)]
    answers: Option<ReplyId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ProjectReference)]
    from_project: Option<ProjectReference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = bool)]
    open: Option<bool>,
}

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
            open: None,
            layout: Layout::default(),
        }
    }

    fn is(&self, kind: ReplyKind) -> bool {
        self.kind == Some(kind)
    }
}

/// An inbox item as the inbox checked it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct InboxItem {
    /// `IN-12`, as the file keeps it (any case); one in every item of a checked inbox ([`super::Inbox::read`]).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ItemId)]
    id: Option<ItemId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    text: Option<String>,
    /// One in every item of a checked inbox.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = InboxState)]
    state: Option<InboxState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    created_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Actor)]
    created_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    updated_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ProjectReference)]
    from_project: Option<ProjectReference>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Actor)]
    updated_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    reason: Option<String>,
    /// The keys of the tasks it became.
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<TaskHandle>)]
    tasks: Option<Vec<TaskHandle>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    decided_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Actor)]
    decided_by: Option<Actor>,
    /// Each of the thread's entries, one that isn't a reply object read as a reply with no fields.
    #[serde(
        default,
        deserialize_with = "lenient_replies",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<ServedReply>)]
    replies: Option<Vec<ReplyRecord>>,
    #[serde(skip)]
    layout: Layout,
}

// Read from any object: its inbox checks it has an ID and a state
json_record!(InboxItem, Serialize);

/// A thread as stored: every entry a reply, one that isn't an object one with no fields; none when it isn't a list.
fn lenient_replies<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Vec<ReplyRecord>>, D::Error> {
    let no_fields = || serde_json::from_str("{}").expect("a reply has no required field");
    Ok(lenient_each(deserializer)?.map(|entries| {
        entries
            .into_iter()
            .map(|entry| entry.unwrap_or_else(no_fields))
            .collect()
    }))
}

impl InboxItem {
    /// A new, open item number `number`: `text` as `by` noted it at `at`; `from` the project it comes from, when that
    /// isn't the inbox's own (ATM-772).
    #[must_use]
    pub fn new(
        number: u64,
        text: &str,
        by: &Actor,
        at: Instant,
        from: Option<&ProjectReference>,
    ) -> Self {
        Self {
            id: Some(ItemId::numbered(number)),
            text: Some(text.to_string()),
            state: Some(InboxState::Created),
            created_at: Some(at),
            created_by: Some(by.clone()),
            updated_at: Some(at),
            from_project: from.cloned(),
            updated_by: None,
            reason: None,
            tasks: None,
            decided_at: None,
            decided_by: None,
            replies: None,
            layout: Layout::default(),
        }
    }

    /// The fields its thread's replies have but couldn't read ([`MalformedField`]), each with its reply's place in the
    /// thread, from 1, in the thread's order.
    #[must_use]
    pub fn malformed_reply_fields(&self) -> Vec<(usize, MalformedField)> {
        self.replies
            .iter()
            .flatten()
            .enumerate()
            .flat_map(|(at, reply)| {
                reply
                    .malformed_fields()
                    .into_iter()
                    .map(move |field| (at + 1, field))
            })
            .collect()
    }

    /// Its ID in its project (`IN-12`), as the file keeps it: one in every item of a checked inbox
    /// ([`super::Inbox::read`]), none where the file gives none that is one.
    #[must_use]
    pub fn id(&self) -> Option<&ItemId> {
        self.id.as_ref()
    }

    /// The text the file gives as its ID when that is no item's ID: what the inbox's check names.
    pub(super) fn refused_id(&self) -> Option<&str> {
        self.layout
            .refused("id")
            .and_then(serde_json::Value::as_str)
    }

    /// Its state, none when the file gives none atm knows: what the inbox's check reads.
    pub(super) fn given_state(&self) -> Option<InboxState> {
        self.state
    }

    /// The number its ID names.
    #[must_use]
    pub fn number(&self) -> u64 {
        self.id.as_ref().map_or(0, ItemId::number)
    }

    /// Where it is: open, discarded or injected.
    #[must_use]
    pub fn state(&self) -> InboxState {
        self.state.unwrap_or(InboxState::Created)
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
    pub fn decided_by(&self) -> Option<&Actor> {
        self.decided_by.as_ref()
    }

    /// Its thread as it reads now, oldest first: each reply, a question with whether it is still open.
    #[must_use]
    pub fn thread(&self) -> Vec<ThreadReply> {
        let open = self.open_questions();
        self.replies()
            .iter()
            .map(|reply| {
                let id = reply.id.clone();
                ThreadReply {
                    open: id.as_ref().is_some_and(|id| open.contains(id)),
                    id,
                    kind: reply.kind,
                    by: reply.by.clone(),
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
    pub fn created_by(&self) -> Option<&Actor> {
        self.created_by.as_ref()
    }

    /// The project it came from, when that isn't the inbox's own.
    #[must_use]
    pub fn from_project(&self) -> Option<&ProjectReference> {
        self.from_project.as_ref()
    }

    /// When it was discarded or injected; none when the file's stamp isn't a time.
    #[must_use]
    pub fn decided_at(&self) -> Option<Instant> {
        self.decided_at
    }

    /// The keys of the tasks it became, once injected.
    pub fn tasks(&self) -> impl Iterator<Item = &TaskHandle> {
        self.tasks.iter().flatten()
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
    pub fn asks(&self, id: &ReplyId) -> bool {
        self.replies()
            .iter()
            .any(|r| r.id.as_ref() == Some(id) && r.is(ReplyKind::Question))
    }

    /// The IDs of its questions no answer names yet, oldest first (derived: nothing is stored for it).
    #[must_use]
    pub fn open_questions(&self) -> Vec<ReplyId> {
        let replies = self.replies();
        let answered = |id: &ReplyId| {
            replies
                .iter()
                .any(|r| r.is(ReplyKind::Answer) && r.answers.as_ref() == Some(id))
        };
        replies
            .iter()
            .filter(|r| r.is(ReplyKind::Question))
            .filter_map(|r| r.id.as_ref())
            .filter(|id| !answered(id))
            .cloned()
            .collect()
    }

    /// Whether it waits on its requester: open, with a question no answer names yet.
    #[must_use]
    pub fn waits_on_requester(&self) -> bool {
        self.state() == InboxState::Created && !self.open_questions().is_empty()
    }

    /// Its text is `text` from now on, as `by` changed it at `at`.
    pub fn edit(&mut self, text: &str, by: &Actor, at: Instant) {
        self.text = Some(text.to_string());
        self.updated_at = Some(at);
        self.updated_by = Some(by.clone());
    }

    /// It is discarded: not to be done, for `reason`, as `by` decided at `at`.
    pub fn discard(&mut self, reason: &str, by: &Actor, at: Instant) {
        self.state = Some(InboxState::Discarded);
        self.reason = Some(reason.to_string());
        self.decided_at = Some(at);
        self.decided_by = Some(by.clone());
        self.updated_at = Some(at);
    }

    /// It is open again, as `by` brought it back at `at`: its reason and its decision go.
    pub fn restore(&mut self, by: &Actor, at: Instant) {
        (self.reason, self.decided_at, self.decided_by) = (None, None, None);
        for gone in ["reason", "decided_at", "decided_by"] {
            self.layout.forget(gone);
        }
        self.state = Some(InboxState::Created);
        self.updated_at = Some(at);
        self.updated_by = Some(by.clone());
    }

    /// It became the tasks `keys`, as `by` recorded at `at`: injected, for good.
    pub fn inject(&mut self, keys: &[TaskHandle], by: &Actor, at: Instant) {
        self.state = Some(InboxState::Injected);
        self.tasks = Some(keys.to_vec());
        self.decided_at = Some(at);
        self.decided_by = Some(by.clone());
        self.updated_at = Some(at);
    }

    /// `reply` goes at the end of its thread (its first, when it has none), numbered one past the thread's highest.
    /// Who may reply, and when, is the inbox's rules' to say first.
    pub fn add_reply(&mut self, reply: &NewReply) -> InboxReply {
        let number = self
            .replies()
            .iter()
            .filter_map(|r| r.id.as_ref().map(ReplyId::number))
            .max()
            .map_or(1, |n| n + 1);
        let added = InboxReply {
            id: ReplyId::numbered(number),
            kind: reply.kind,
            by: reply.by.clone(),
            at: reply.at,
            body: reply.body.to_string(),
            answers: reply.answers.cloned(),
            from_project: reply.from_project.cloned(),
        };
        self.replies
            .get_or_insert_with(Vec::new)
            .push(ReplyRecord::of(&added));
        self.updated_at = Some(reply.at);
        added
    }

    /// The item as it is shown: as the file has it, each question of its thread saying whether it is `open`.
    pub(super) fn with_open_questions(&self) -> Self {
        let open = self.open_questions();
        let mut shown = self.clone();
        for reply in shown.replies.iter_mut().flatten() {
            if reply.is(ReplyKind::Question) {
                reply.open = Some(reply.id.as_ref().is_some_and(|id| open.contains(id)));
            }
        }
        shown
    }
}

#[cfg(test)]
mod tests;
