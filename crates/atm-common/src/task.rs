mod assignment;
mod code_review_link;
mod conversation;
mod editing;
mod history_entry;
mod mentions;
mod notes;
mod reading;
mod values;
mod writing;

pub use assignment::{
    Assignment, BEAT_EVERY, Heartbeat, HeartbeatSource, LISTENING_FOR, WORKER_GONE_AFTER,
};
pub use code_review_link::CodeReviewLink;
pub use conversation::{
    Comment, CommentId, CommentText, MAX_COMMENT, NewComment, Thread, WaitingOn, may_resolve,
};
pub use history_entry::HistoryEntry;
pub use notes::{Answer, MAX_NOTE, Note, NoteId, NoteKind, NoteText, Question};
pub use values::{
    BlockedOn, Collaborator, Outcome, ReviewMode, ReviewState, SprintNaming, SprintReviewState,
    TaskResolution,
};

use serde::{Deserialize, Serialize};
use serde_json::Number;

use crate::hlc::{FieldClocks, Hlc};
use crate::ids::{
    CommitSha, ComponentId, Label, PriorityId, ProjectPath, ProjectReference, ReleaseId, Source,
    SprintId, StatusId, TaskAlias, TaskId, TaskKey, TaskReference, TypeId,
};
use crate::json_record::{lenient, lenient_list, lenient_object};
use crate::record_version::VersionSlot;
use crate::{Actor, Collection, Instant, Person, PullRequestRef, RecordVersion};

/// A task as the project holds it. Read from any object: no field is required, and each reads anything (as absent when
/// it is of the wrong type).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Task {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = TaskId)]
    id: Option<TaskId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = TaskKey)]
    key: Option<TaskKey>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = u64)]
    number: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<TaskAlias>)]
    aliases: Option<Vec<TaskAlias>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    name: Option<String>,
    #[serde(
        rename = "type",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = TypeId)]
    type_id: Option<TypeId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = StatusId)]
    status: Option<StatusId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    description: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = f64)]
    phase: Option<Number>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = PriorityId)]
    priority: Option<PriorityId>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Label>)]
    labels: Option<Vec<Label>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<TaskReference>)]
    dependencies: Option<Vec<TaskReference>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<String>)]
    requirements: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<String>)]
    use_cases: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<ProjectPath>)]
    files: Option<Vec<ProjectPath>>,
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
    #[specta(type = Instant)]
    updated_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    started_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    completed_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    skipped_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Actor)]
    agent: Option<Actor>,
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
    #[specta(type = Actor)]
    updated_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Actor)]
    started_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Actor)]
    completed_by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Person)]
    started_by_person: Option<Person>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Person)]
    completed_by_person: Option<Person>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = CommitSha)]
    commit: Option<CommitSha>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<CommitSha>)]
    commits: Option<Vec<CommitSha>>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = PullRequestRef)]
    pr: Option<PullRequestRef>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    merged_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    review_requested_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = BlockedOn)]
    waiting_on: Option<BlockedOn>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Question>)]
    questions: Option<Vec<Question>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    blocked_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<HistoryEntry>)]
    blocks: Option<Vec<HistoryEntry>>,
    #[serde(
        rename = "reviews",
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<HistoryEntry>)]
    review_rounds: Option<Vec<HistoryEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<HistoryEntry>)]
    attempts: Option<Vec<HistoryEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<CodeReviewLink>)]
    code_reviews: Option<Vec<CodeReviewLink>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Note>)]
    notes: Option<Vec<Note>>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = HistoryEntry)]
    last_failure: Option<HistoryEntry>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = SprintId)]
    sprint: Option<SprintId>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<HistoryEntry>)]
    sprint_history: Option<Vec<HistoryEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReleaseId)]
    release: Option<ReleaseId>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<ComponentId>)]
    components: Option<Vec<ComponentId>>,
    #[serde(
        rename = "review",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReviewMode)]
    review_mode: Option<ReviewMode>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReviewState)]
    review_state: Option<ReviewState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    reviewed_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = SprintReviewState)]
    sprint_review: Option<SprintReviewState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Collaborator)]
    with: Option<Collaborator>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<TaskReference>)]
    related: Option<Vec<TaskReference>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = TaskResolution)]
    resolution: Option<TaskResolution>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = TaskReference)]
    duplicate_of: Option<TaskReference>,
    #[serde(
        rename = "from",
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Source>)]
    sources: Option<Vec<Source>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ProjectReference)]
    from_project: Option<ProjectReference>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Comment>)]
    comments: Option<Vec<Comment>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Collection)]
    collection: Option<Collection>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Assignment)]
    owner: Option<Assignment>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Assignment)]
    worker: Option<Assignment>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Heartbeat)]
    heartbeat: Option<Heartbeat>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = FieldClocks)]
    clocks: Option<FieldClocks>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Hlc)]
    deleted: Option<Hlc>,
    #[serde(rename = "read_version", default, skip_serializing)]
    #[specta(skip)]
    version: VersionSlot,
}

crate::record_fields::record_fields!(
    Task, TaskField {
        Id => id,
        Key => key,
        Number => number,
        Aliases => aliases,
        Name => name,
        TypeId => type_id as "type",
        Status => status,
        Description => description,
        Phase => phase,
        Priority => priority,
        Labels => labels,
        Dependencies => dependencies,
        Requirements => requirements,
        UseCases => use_cases,
        Files => files,
        CreatedAt => created_at,
        UpdatedAt => updated_at,
        StartedAt => started_at,
        CompletedAt => completed_at,
        SkippedAt => skipped_at,
        Agent => agent,
        CreatedBy => created_by,
        UpdatedBy => updated_by,
        StartedBy => started_by,
        CompletedBy => completed_by,
        StartedByPerson => started_by_person,
        CompletedByPerson => completed_by_person,
        Commit => commit,
        Commits => commits,
        Pr => pr,
        MergedAt => merged_at,
        ReviewRequestedAt => review_requested_at,
        WaitingOn => waiting_on,
        Questions => questions,
        BlockedAt => blocked_at,
        Blocks => blocks,
        ReviewRounds => review_rounds as "reviews",
        Attempts => attempts,
        CodeReviews => code_reviews,
        Notes => notes,
        LastFailure => last_failure,
        Sprint => sprint,
        SprintHistory => sprint_history,
        Release => release,
        Components => components,
        ReviewMode => review_mode as "review",
        ReviewState => review_state,
        ReviewedAt => reviewed_at,
        SprintReview => sprint_review,
        With => with,
        Related => related,
        Resolution => resolution,
        DuplicateOf => duplicate_of,
        Sources => sources as "from",
        FromProject => from_project,
        Comments => comments,
        Collection => collection,
        Owner => owner,
        Worker => worker,
        Heartbeat => heartbeat,
        Clocks => clocks,
        Deleted => deleted,
    }
    stamps [UpdatedAt, UpdatedBy, Clocks]
);

impl crate::merge_rule::ClockedRecord for Task {
    const BOOKKEEPING: &'static [TaskField] = &[TaskField::Clocks, TaskField::Deleted];
    const ADD_ONLY: &'static [TaskField] = &[
        TaskField::Commits,
        TaskField::Related,
        TaskField::Notes,
        TaskField::Blocks,
        TaskField::ReviewRounds,
        TaskField::Attempts,
        TaskField::SprintHistory,
    ];

    fn unite(&mut self, other: &Self, field: TaskField) {
        use crate::merge_rule::{dated_union, interval_union, set_union};
        let intervals = |a: &Option<Vec<HistoryEntry>>, b: &Option<Vec<HistoryEntry>>| {
            Some(interval_union(
                a.as_deref(),
                b.as_deref(),
                HistoryEntry::from,
                |entry| entry.to().is_some(),
            ))
        };
        match field {
            TaskField::Commits => {
                self.commits = Some(set_union(self.commits.as_deref(), other.commits.as_deref()));
            }
            TaskField::Related => {
                self.related = Some(set_union(self.related.as_deref(), other.related.as_deref()));
            }
            TaskField::Notes => {
                self.notes = Some(dated_union(
                    self.notes.as_deref(),
                    other.notes.as_deref(),
                    Note::at,
                ));
            }
            TaskField::Blocks => self.blocks = intervals(&self.blocks, &other.blocks),
            TaskField::ReviewRounds => {
                self.review_rounds = intervals(&self.review_rounds, &other.review_rounds);
            }
            TaskField::Attempts => self.attempts = intervals(&self.attempts, &other.attempts),
            TaskField::SprintHistory => {
                self.sprint_history = intervals(&self.sprint_history, &other.sprint_history);
            }
            _ => {}
        }
    }

    fn clocks(&self) -> Option<&FieldClocks> {
        self.clocks.as_ref()
    }

    fn set_clocks(&mut self, clocks: FieldClocks) {
        self.clocks = (!clocks.is_empty()).then_some(clocks);
    }

    fn deleted(&self) -> Option<&Hlc> {
        self.deleted.as_ref()
    }

    fn set_deleted(&mut self, at: Option<Hlc>) {
        self.deleted = at;
    }

    fn written_at(&self) -> Option<Instant> {
        self.updated_at
    }
}

impl Task {
    /// A task with no fields yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The version its store gave when it was read, which a write of it names; none when it wasn't read from a store
    /// that keeps versions.
    #[must_use]
    pub fn version(&self) -> Option<&RecordVersion> {
        self.version.get()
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
        self.collection = (collection != Collection::Tasks).then_some(collection);
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests;
