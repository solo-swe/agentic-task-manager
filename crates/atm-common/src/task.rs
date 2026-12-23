//! A task: the entity every layer shares, a struct of typed fields read and written with serde ([`crate::json_record`]).
//! Each field is read leniently, as the task file's readers always were: one of the wrong type reads as absent (`atm
//! doctor` reports it) and is written back as it was until the task changes it. What this atm doesn't know of a task
//! (a newer atm's fields, another tool's) is kept as it is, and its fields keep their order: a task read and written
//! again is byte for byte the same, and a field a change gives it goes after the others, in the order the change set
//! them, as the task file has always had them.

mod code_review_link;
mod conversation;
mod editing;
mod history_entry;
mod mentions;
mod notes;
mod reading;
mod values;
mod writing;

pub use code_review_link::CodeReviewLink;
pub use conversation::{
    Comment, CommentId, CommentText, MAX_COMMENT, NewComment, Thread, WaitingOn, may_resolve,
};
pub use history_entry::HistoryEntry;
pub use notes::{Answer, MAX_NOTE, Note, NoteKind, NoteText, Question};
pub use values::{
    BlockedOn, Collaborator, Outcome, ReviewMode, ReviewState, SprintNaming, SprintReviewState,
    TaskResolution,
};

use serde::{Deserialize, Serialize};
use serde_json::Number;

use crate::ids::{
    CommitSha, ComponentId, Label, PriorityId, ProjectPath, ProjectReference, ReleaseId, Source,
    SprintId, StatusId, TaskAlias, TaskId, TaskKey, TaskReference, TypeId,
};
use crate::json_record::{Layout, json_record, lenient, lenient_list, lenient_object};
use crate::{Actor, Collection, Instant, Person, PullRequestRef};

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
    id: Option<TaskId>,
    /// The key a served task carries right after its ID: never stored.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    key: Option<TaskKey>,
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
    aliases: Option<Vec<TaskAlias>>,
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
    type_id: Option<TypeId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    status: Option<StatusId>,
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
    priority: Option<PriorityId>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    labels: Option<Vec<Label>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    dependencies: Option<Vec<TaskReference>>,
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
    files: Option<Vec<ProjectPath>>,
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
    agent: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    created_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    updated_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    started_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    completed_by: Option<Actor>,
    /// The person whose agent (or who, in a terminal) started its work: the working copy's user (ATM-900).
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    started_by_person: Option<Person>,
    /// The person whose agent (or who) finished it.
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    completed_by_person: Option<Person>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    commit: Option<CommitSha>,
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
    waiting_on: Option<BlockedOn>,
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
    components: Option<Vec<ComponentId>>,
    #[serde(
        rename = "review",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    review_mode: Option<ReviewMode>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    review_state: Option<ReviewState>,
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
    sprint_review: Option<SprintReviewState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    with: Option<Collaborator>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    related: Option<Vec<TaskReference>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    resolution: Option<TaskResolution>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    duplicate_of: Option<TaskReference>,
    /// What it was made from: inbox items, other tasks (§4.2 of docs/inbox-as-tasks-design.md).
    #[serde(
        rename = "from",
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    sources: Option<Vec<Source>>,
    /// The project that left it here (`atm inbox add --project`, ATM-772): another project's agent.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    from_project: Option<ProjectReference>,
    /// Its conversation (§4.1): the comments of its threads, in the order they were written.
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    comments: Option<Vec<Comment>>,
    /// The collection it belongs to (ADR-020), set when it is added and never changed: none is `tasks`.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    collection: Option<Collection>,
    #[serde(skip)]
    layout: Layout,
}

// Read from any object: no field is required, and each reads anything (as absent when it is of the wrong type)
json_record!(Task, Serialize);

impl Task {
    /// A task with no fields yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Its ID, when it has one (ATM-681: the one copy); none when the field holds something that isn't one.
    #[must_use]
    pub fn id(&self) -> Option<&TaskId> {
        self.id.as_ref()
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its status, one of the project's own (`meta.statuses`); the rules act on its kind.
    #[must_use]
    pub fn status(&self) -> Option<&StatusId> {
        self.status.as_ref()
    }

    /// The sprint it is in, as written on the task; none in the backlog, or when it names no sprint's ID.
    #[must_use]
    pub fn sprint(&self) -> Option<&SprintId> {
        self.sprint.as_ref()
    }

    /// The collection it belongs to (ADR-020): `tasks` when it says none.
    #[must_use]
    pub fn collection(&self) -> Collection {
        self.collection.unwrap_or_default()
    }

    /// It belongs to `collection` (`tasks` writes no field). Only a store sets it, when the task is added.
    pub fn set_collection(&mut self, collection: Collection) {
        if collection == Collection::Tasks {
            Self::take(&mut self.collection, &mut self.layout, "collection");
        } else {
            Self::put(
                &mut self.collection,
                &mut self.layout,
                "collection",
                collection,
            );
        }
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.layout
            .writes_nothing(Self::serialize(self, serde_json::value::Serializer))
    }
}

/// How a change sets a field: the field takes its place among those the task has (the last, for one it didn't have),
/// and goes with it when it is unset.
impl Task {
    /// `slot` (the field `name`) becomes `value`.
    fn put<T>(slot: &mut Option<T>, layout: &mut Layout, name: &str, value: T) {
        *slot = Some(value);
        layout.place(name);
    }

    /// `slot` (the field `name`) goes, typed or as stored. Whether the task had it.
    fn take<T>(slot: &mut Option<T>, layout: &mut Layout, name: &str) -> bool {
        let typed = slot.take().is_some();
        layout.remove(name) || typed
    }
}

#[cfg(test)]
mod tests;
