use atm_common::inbox::TaskState;
use atm_common::{
    BlockedOn, Kind, PriorityId, ReleaseId, ReviewMode, SprintId, StatusId, Task, TaskId, TaskKey,
    TaskReference, TaskResolution, Vocabulary,
};
use serde::Serialize;

use crate::commit_location::CommitLocation;
use crate::foreign::ForeignTasks;
use crate::waiting::{CodeReviewStatuses, ReviewLink, UserNeed, WaitState};
use crate::work::Work;

/// `{task, derived}`.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct TaskView {
    /// With its key beside its UUID, with task keys (ADR-007 §1).
    pub task: Task,
    pub derived: DerivedFacts,
}

const LEFT_OFF_A_CARD: [&str; 6] = [
    "description",
    "files",
    "requirements",
    "use_cases",
    "sprint_history",
    "notes",
];

impl TaskView {
    #[must_use]
    pub fn id(&self) -> Option<&TaskId> {
        self.task.id()
    }

    /// The view as a board's card shows it (ATM-1360): without what only the details show (the description, files,
    /// requirements and use cases, the sprints it went through, its work's spans), the tasks it links but those it
    /// waits for, which its waiting line names (ATM-1485), and its notes but the latest left with a review request,
    /// which the card's waiting line shows.
    #[must_use]
    pub fn as_card(mut self) -> Self {
        let review_note = self
            .task
            .notes()
            .filter(|n| n.kind() == Some(atm_common::task::NoteKind::Review))
            .max_by(|a, b| a.at().cmp(&b.at()))
            .and_then(|n| serde_json::to_value(n).ok());
        let mut value = serde_json::to_value(&self.task).unwrap_or_default();
        if let serde_json::Value::Object(fields) = &mut value {
            fields.retain(|name, _| !LEFT_OFF_A_CARD.contains(&name.as_str()));
            if let Some(note) = review_note {
                fields.insert("notes".into(), serde_json::Value::Array(vec![note]));
            }
        }
        if let Ok(task) = serde_json::from_value(value) {
            self.task = task;
        }
        let waiting_for = &self.derived.waiting_for;
        self.derived
            .linked
            .retain(|link| waiting_for.iter().any(|r| r.task() == Some(&link.id)));
        self.derived.work = None;
        self
    }

    /// The view as a row of the List shows it: without its files and the sprints it went through, its description
    /// cut to the excerpt the row shows, its notes but the latest left with a review request and the latest outcome or
    /// handoff, which the row's waiting and note lines show.
    #[must_use]
    pub fn as_row(mut self) -> Self {
        use atm_common::task::NoteKind;
        let latest = |kinds: &[NoteKind]| {
            self.task
                .notes()
                .filter(|n| n.kind().is_some_and(|k| kinds.contains(&k)))
                .max_by(|a, b| a.at().cmp(&b.at()))
                .and_then(|n| serde_json::to_value(n).ok())
        };
        let notes: Vec<_> = [
            latest(&[NoteKind::Review]),
            latest(&[NoteKind::Outcome, NoteKind::Handoff]),
        ]
        .into_iter()
        .flatten()
        .collect();
        let mut value = serde_json::to_value(&self.task).unwrap_or_default();
        if let serde_json::Value::Object(fields) = &mut value {
            fields.retain(|name, _| !LEFT_OFF_A_ROW.contains(&name.as_str()));
            if let Some(serde_json::Value::String(text)) = fields.get_mut("description")
                && let Some((cut, _)) = text.char_indices().nth(ROW_EXCERPT_CHARS)
            {
                text.truncate(cut);
            }
            if !notes.is_empty() {
                fields.insert("notes".into(), serde_json::Value::Array(notes));
            }
        }
        if let Ok(task) = serde_json::from_value(value) {
            self.task = task;
        }
        self
    }
}

const LEFT_OFF_A_ROW: [&str; 3] = ["files", "sprint_history", "notes"];

const ROW_EXCERPT_CHARS: usize = 400;

/// What atm derives for a task.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a fact of the served view, not a state of this struct"
)]
pub struct DerivedFacts {
    /// Its status's kind; none for a status the project doesn't define.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Kind)]
    pub kind: Option<Kind>,
    /// Its work by one rule, every attempt and round (ATM-721).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Work)]
    pub work: Option<Work>,
    /// Its sprint, as the sprints served with the tasks count them (ATM-720).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = SprintId)]
    pub sprint: Option<SprintId>,
    /// How many sprints it was carried through before this one.
    #[serde(skip_serializing_if = "is_zero")]
    pub carried: usize,
    /// Left unfinished in a closed sprint (ATM-719): the loop never takes it until it is moved.
    #[serde(skip_serializing_if = "is_false")]
    pub in_closed_sprint: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = TaskResolution)]
    pub resolution: Option<TaskResolution>,
    /// The tasks that depend on it, relate to it and duplicate it (ATM-719).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub required_by: Vec<TaskId>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related_by: Vec<TaskId>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub duplicated_by: Vec<TaskId>,
    /// The tasks of this project it links (its dependencies, the tasks depending on it, those related to it either
    /// way, the one it duplicates and those duplicating it), each once, in that order, so a front end shows them with
    /// no other task loaded (ATM-1239); one in neither the working tasks nor the archive is left out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub linked: Vec<TaskLink>,
    /// An inbox item's tasks (docs/inbox-as-tasks-design.md §4.2, read from their end), each as it is now.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Vec<TaskState>)]
    pub made_into: Option<Vec<TaskState>>,
    /// To do, every dependency done, and nothing wrong with it.
    pub ready: bool,
    /// A to-do task's unfinished dependencies.
    pub waiting_for: Vec<TaskReference>,
    /// What a tolerant read found wrong with it (T-377), as atm-db reports it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Vec<String>)]
    pub problems: Option<Vec<String>>,
    /// Who a blocked task waits on.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = BlockedOn)]
    pub waiting_on: Option<BlockedOn>,
    pub priority: PriorityId,
    pub effective_review: ReviewMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReleaseId)]
    pub effective_release: Option<ReleaseId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub stage: Option<&'static str>,
    /// Where its commit is (ATM-1165): the branch, the base, the release; none without a commit this clone has.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = CommitLocation)]
    pub commit_location: Option<CommitLocation>,
    /// From the archive.
    pub archived: bool,
    /// The linked working copy it is shown from, its branch (else its path), where its copy there got furthest
    /// (ATM-724, ATM-1242: the tasks route merges them); none for the main working copy's.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub from_worktree: Option<String>,
    /// The other projects' tasks it names, by reference, as they are there (ADR-007 §7).
    #[serde(skip_serializing_if = "ForeignTasks::is_empty")]
    pub foreign: ForeignTasks,
    /// Who it waits on, since when (ATM-717).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = WaitState)]
    pub waiting: Option<WaitState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = UserNeed)]
    pub needs_you: Option<UserNeed>,
    /// Whether agent work is left on it.
    pub agent_work: bool,
    /// The code review it waits on.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReviewLink)]
    pub review: Option<ReviewLink>,
    /// Where each of its code reviews stands (ATM-621).
    #[serde(skip_serializing_if = "CodeReviewStatuses::is_empty")]
    pub review_statuses: CodeReviewStatuses,
}

/// What a task's view shows of a task of this project it links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskLink {
    pub id: TaskId,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = TaskKey)]
    pub key: Option<TaskKey>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = StatusId)]
    pub status: Option<StatusId>,
    /// Its status's kind; none for a status the project doesn't define.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Kind)]
    pub kind: Option<Kind>,
    pub archived: bool,
}

impl TaskLink {
    /// Task `task` (`id`), linked: from the archive or not.
    #[must_use]
    pub fn of(
        id: TaskId,
        task: &Task,
        archived: bool,
        settings: &atm_common::Project,
        vocab: &Vocabulary,
    ) -> Self {
        Self {
            id,
            key: atm_common::keys::key_of(settings, task),
            name: task.name().unwrap_or_default().to_owned(),
            status: task.status().cloned(),
            kind: task.kind(vocab),
            archived,
        }
    }
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
fn is_false(b: &bool) -> bool {
    !*b
}

#[cfg(test)]
mod tests;
