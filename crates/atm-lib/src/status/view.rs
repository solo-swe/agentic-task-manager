use atm_common::archive::{ArchiveHint, StrandedTask};
use atm_common::{Actor, BlockedOn, Instant, ReleaseId, SprintId, TaskId, TaskReference};
use serde::{Serialize, Serializer};

use crate::summary::NamedTask;

/// How many tasks have each value of a field, in the order the values come; served as an object. A value is the
/// field's text as stored, or `None` for a task without one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally(pub Vec<(String, usize)>);

impl Tally {
    pub(crate) fn add(&mut self, value: String) {
        match self.0.iter_mut().find(|(v, _)| *v == value) {
            Some((_, n)) => *n += 1,
            None => self.0.push((value, 1)),
        }
    }

    /// How many tasks have `value`, if any does.
    #[must_use]
    pub fn get(&self, value: &str) -> Option<usize> {
        self.0.iter().find(|(v, _)| v == value).map(|(_, n)| *n)
    }
}

impl Serialize for Tally {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(v, n)| (v, n)))
    }
}

/// The active sprint: what it is (each part only when it has one), and its tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SprintStatus {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<SprintId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// Its due date, as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release: Option<ReleaseId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<Instant>,
    pub done: usize,
    /// Its tasks but the skipped.
    pub tasks: usize,
    /// The batch tasks waiting for the end-of-sprint review: they wait on the user (SR-4.4).
    pub review_pending: Vec<Option<TaskId>>,
}

/// A task in progress, and who works on it: its claim's agent, else who started it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkInProgress {
    pub id: Option<TaskId>,
    pub name: String,
    pub by: Option<Actor>,
}

/// A task to do that waits for unfinished dependencies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DependentTask {
    pub id: Option<TaskId>,
    pub name: String,
    pub on: Vec<TaskReference>,
}

/// Another worktree of the clone where a task waits (T-204), by its branch (none: detached), as the coordination
/// record has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OtherCopy {
    pub branch: Option<atm_common::BranchName>,
}

/// A blocked task: here, or in another worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockedTask {
    pub id: Option<TaskId>,
    /// Its name; empty for one in another worktree this copy doesn't have.
    pub name: String,
    #[serde(flatten)]
    pub elsewhere: Option<OtherCopy>,
    pub waiting_on: Option<BlockedOn>,
    pub questions: Vec<atm_common::task::Question>,
}

/// A task in review: here, or in another worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskInReview {
    pub id: Option<TaskId>,
    /// Its name; empty for one in another worktree this copy doesn't have.
    pub name: String,
    #[serde(flatten)]
    pub elsewhere: Option<OtherCopy>,
    pub since: Option<Instant>,
    /// Its latest code review (ATM-1145), when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<atm_common::review::ReviewRef>,
}

/// A task's size, as one line of JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskSize {
    pub id: Option<TaskId>,
    pub bytes: atm_common::ByteCount,
}

/// What atm suggests doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub archive: ArchiveHint,
}

/// The overview `atm project status` reports, of the tasks in its scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectStatus {
    pub sprint: Option<SprintStatus>,
    pub tasks: usize,
    /// By status: the vocabulary's first, in its order, then the others (`None` for a task without one).
    pub by_status: Tally,
    /// By sprint, `backlog` for a task in none.
    pub by_sprint: Tally,
    pub by_type: Tally,
    pub by_label: Tally,
    pub in_progress: Vec<WorkInProgress>,
    pub in_review: Vec<TaskInReview>,
    pub blocked: Vec<BlockedTask>,
    pub waiting_on_dependencies: Vec<DependentTask>,
    /// What the loop takes next, by its default selection.
    pub next: Option<NamedTask>,
    /// Why nothing is next.
    pub next_reason: Option<String>,
    /// The working task data's stored size (served as a number of bytes).
    pub file_bytes: atm_common::ByteCount,
    /// The three largest.
    pub largest_tasks: Vec<TaskSize>,
    pub archived: usize,
    /// The archive's stored size.
    pub archive_bytes: atm_common::ByteCount,
    /// Open tasks left in closed sprints (T-330), whatever the scope.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub open_in_closed_sprints: Vec<StrandedTask>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggest: Option<Suggestion>,
    /// A store switch this clone can't follow yet (ADR-022 §9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store_switch: Option<crate::store_switch::StoreSwitch>,
}
