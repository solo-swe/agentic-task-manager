//! A task: the entity every layer shares, a struct of typed fields read and written with serde ([`crate::stored`]).
//! Each field is read leniently, as the task file's readers always were: one of the wrong type reads as absent (`atm
//! doctor` reports it) and is written back as it was until the task changes it. What this atm doesn't know of a task
//! (a newer atm's fields, another tool's) is kept as it is, and its fields keep their order: a task read and written
//! again is byte for byte the same, and a field a change gives it goes after the others, in the order the change set
//! them, as the task file has always had them.

mod code_review_link;
mod editing;
mod history_entry;
mod notes;
mod reading;
mod writing;

pub use code_review_link::CodeReviewLink;
pub use editing::{ListField, TextField};
pub use history_entry::HistoryEntry;
pub use notes::{Answer, MAX_NOTE, Note, NoteKind, NoteText, Question};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

use crate::Instant;
use crate::PullRequestRef;
use crate::ids::{ReleaseId, SprintId};
use crate::stored::{StoredLayout, lenient, lenient_list, lenient_object, stored_record};

/// A task as the project holds it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Task {
    /// Its UUID; in a file from before task keys, its ID (`T-001`).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    id: Option<String>,
    /// The key a served task carries right after its ID: never stored.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    key: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    number: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    aliases: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    name: Option<String>,
    #[serde(
        rename = "type",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    type_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    status: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    description: Option<String>,
    /// Before sprints, a number (`atm db migrate` turns phases into sprints).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    phase: Option<Number>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    priority: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    labels: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    dependencies: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    requirements: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    use_cases: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    files: Option<Vec<String>>,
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
    updated_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    started_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    completed_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    skipped_at: Option<Instant>,
    /// Before v4: who started it (`started_by` now).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    agent: Option<String>,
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
    updated_by: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    started_by: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    completed_by: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    commit: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    pr: Option<PullRequestRef>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    merged_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    review_requested_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    waiting_on: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    questions: Option<Vec<Question>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    blocked_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    blocks: Option<Vec<HistoryEntry>>,
    /// Its review rounds that ended.
    #[serde(
        rename = "reviews",
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    review_rounds: Option<Vec<HistoryEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    attempts: Option<Vec<HistoryEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    code_reviews: Option<Vec<CodeReviewLink>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    notes: Option<Vec<Note>>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    last_failure: Option<HistoryEntry>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    sprint: Option<SprintId>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    sprint_history: Option<Vec<HistoryEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    release: Option<ReleaseId>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    components: Option<Vec<String>>,
    #[serde(
        rename = "review",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    review_mode: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    review_state: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    reviewed_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    sprint_review: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    with: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    related: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    resolution: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    duplicate_of: Option<String>,
    /// The inbox items it was made from (`IN-<n>`).
    #[serde(
        rename = "from",
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    sources: Option<Vec<String>>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(Task, Serialize);

impl Task {
    /// A task with no fields yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The task a stored value is, none when the value isn't an object.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Object(stored) => Some(Self::of_object(stored)),
            _ => None,
        }
    }

    /// The task a stored object is: every field is read leniently, so any object is one.
    ///
    /// # Panics
    /// Never: no field is required, and each reads anything (as absent when it is of the wrong type).
    pub(crate) fn of_object(stored: Map<String, Value>) -> Self {
        Self::of_stored(stored).expect("every field of a task is read leniently")
    }

    /// The task as the value the task file stores.
    #[must_use]
    pub fn into_value(self) -> Value {
        self.to_value()
    }

    /// The task as the value the task file stores, copied.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.to_stored())
    }

    /// Its ID, when it has one as text (ATM-681: the one copy).
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its status, one of the project's own (`meta.statuses`); the rules act on its kind.
    #[must_use]
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// The sprint it is in, as written on the task; none in the backlog, or when it names no sprint's ID.
    #[must_use]
    pub fn sprint(&self) -> Option<&SprintId> {
        self.sprint.as_ref()
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.to_stored().is_empty()
    }
}

/// How a change sets a field: the field takes its place among those the task has (the last, for one it didn't have),
/// and goes with it when it is unset.
impl Task {
    /// `slot` (the field `name`) becomes `value`.
    fn put<T>(slot: &mut Option<T>, layout: &mut StoredLayout, name: &str, value: T) {
        *slot = Some(value);
        layout.place(name);
    }

    /// `slot` (the field `name`) goes, typed or as stored. Whether the task had it.
    fn take<T>(slot: &mut Option<T>, layout: &mut StoredLayout, name: &str) -> bool {
        let typed = slot.take().is_some();
        layout.remove(name) || typed
    }
}

impl From<Task> for Value {
    fn from(task: Task) -> Self {
        task.into_value()
    }
}

#[cfg(test)]
mod tests;
