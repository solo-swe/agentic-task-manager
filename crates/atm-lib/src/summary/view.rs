use atm_common::review::{ReviewId, ReviewRef};
use atm_common::{
    Actor, BlockedOn, Date, Instant, Label, PriorityId, ProjectKey, ReleaseId, SprintId,
    SprintState, TaskId, TaskKey, TaskReference, TypeId,
};
use serde::Serialize;

use crate::sprints::{SprintDeadline, SprintProgress};
use crate::stats::ProgressOverview;
use crate::waiting::ReviewLink;

/// A sprint on the overview's rings and cards: its progress by the one rule, and its deadline while open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SprintNumbers {
    pub id: SprintId,
    pub state: SprintState,
    pub due: Option<Date>,
    pub release: Option<ReleaseId>,
    #[serde(flatten)]
    pub progress: SprintProgress,
    #[serde(flatten)]
    pub deadline: SprintDeadline,
}

/// The active sprint, with its goal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ActiveSprint {
    #[serde(flatten)]
    pub numbers: SprintNumbers,
    pub goal: Option<String>,
}

/// A live claim: the task an agent works on, and where. A claim whose task isn't one atm can read names none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AgentAtWork {
    pub task: Option<TaskId>,
    /// The task's name, capped; empty for a task not in the list.
    pub name: String,
    pub agent: Option<Actor>,
    /// The git branch the claim was made on, as git names it.
    pub branch: Option<atm_common::BranchName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<TaskKey>,
}

/// A task named by the summary: what the loop takes next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct NamedTask {
    pub id: Option<TaskId>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<TaskKey>,
}

/// The task finished last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct FinishedTask {
    pub id: Option<TaskId>,
    pub name: String,
    pub completed_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<TaskKey>,
}

/// Why a task needs the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum UserNeedReason {
    Review,
    Blocked,
    Together,
}

/// A task that needs the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskForYou {
    pub id: Option<TaskId>,
    pub name: String,
    pub reason: UserNeedReason,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<TaskKey>,
    /// In the active sprint, or the project has none.
    pub in_active_sprint: bool,
}

/// How many things need the user, by why.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct NeedsYouCounts {
    pub review: usize,
    pub blocked_on_user: usize,
    pub together: usize,
    pub code_reviews: usize,
}

impl NeedsYouCounts {
    /// One more task needing the user, for `reason`.
    pub fn add(&mut self, reason: UserNeedReason) {
        let count = match reason {
            UserNeedReason::Review => &mut self.review,
            UserNeedReason::Blocked => &mut self.blocked_on_user,
            UserNeedReason::Together => &mut self.together,
        };
        *count += 1;
    }

    /// Everything that needs the user, as the dashboard counts it (`needsYou`): a task in review through a code review
    /// is counted once already (ATM-606).
    #[must_use]
    pub fn total(&self) -> usize {
        self.review + self.blocked_on_user + self.together + self.code_reviews
    }
}

/// What needs the user counted in each of Settings' scopes (ATM-1094): every task's, and the active sprint's only (every
/// task's without an active sprint). Work to do together counts in either once it is ready, its dependencies done; a
/// code review counts in the active sprint's when one of its tasks is there, or it reviews no task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct NeedsYouByScope {
    pub all: NeedsYouCounts,
    pub active_sprint: NeedsYouCounts,
}

/// A code review waiting on the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewForYou {
    pub id: ReviewId,
    pub reference: ReviewRef,
    pub title: String,
    pub why: atm_review::waiting::WaitReason,
    /// Of a task in the active sprint, or the project has none; a review of no task is in none.
    pub in_active_sprint: bool,
}

/// A pull request recorded on the project's tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct PullRequestLine {
    pub number: i64,
    /// Its web address; none when no task recorded one that is a web address.
    pub url: Option<String>,
    pub state: PullRequestState,
}

/// Where a pull request recorded on the tasks stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum PullRequestState {
    Open,
    /// A task of it is merged.
    Merged,
}

/// The project card's git line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct GitLine {
    pub branch: Option<atm_common::BranchName>,
    /// The latest pull request (the highest number).
    pub pr: Option<PullRequestLine>,
}

/// What a card shows besides the task's own fields, by the column it is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(untagged)]
pub enum CardFacts {
    Todo {
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        with_user: bool,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        waiting_for: Vec<TaskReference>,
        #[serde(skip_serializing_if = "Option::is_none")]
        waiting_for_labels: Option<Vec<String>>,
    },
    Active {
        by: Option<Actor>,
        since: Option<Instant>,
    },
    Review {
        since: Option<Instant>,
        #[serde(skip_serializing_if = "Option::is_none")]
        review: Option<ReviewLink>,
    },
    Blocked {
        since: Option<Instant>,
        waiting_on: Option<BlockedOn>,
        questions: usize,
    },
    Done {
        completed_at: Option<Instant>,
    },
}

/// What a project's Kanban card shows, nothing more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct BoardCard {
    pub id: Option<TaskId>,
    pub name: String,
    #[serde(rename = "type")]
    pub task_type: Option<TypeId>,
    pub sprint: Option<SprintId>,
    pub priority: PriorityId,
    pub labels: Vec<Label>,
    #[serde(flatten)]
    pub facts: CardFacts,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<TaskKey>,
}

/// A column: its first cards, and how many there are in all (for "+ N more").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct BoardColumn {
    pub count: usize,
    pub cards: Vec<BoardCard>,
}

/// The project's cards on All projects' board, a column per kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct Board {
    pub todo: BoardColumn,
    pub active: BoardColumn,
    pub review: BoardColumn,
    pub blocked: BoardColumn,
    pub done: BoardColumn,
}

/// The overview card's line: since when, how many tasks, the agent time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct CardStats {
    pub started: Option<Instant>,
    pub tasks: usize,
    pub agent_minutes: i64,
}

/// The Inbox item's badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct InboxBadge {
    /// Items waiting to be triaged.
    pub open: usize,
    /// Its own items' questions waiting on their requester.
    pub questions: usize,
}

/// A project's summary for the dashboard's overview, project selector and All projects board.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ProjectSummary {
    pub total: usize,
    pub done: usize,
    pub skipped: usize,
    pub percent: i64,
    pub active_sprint: Option<ActiveSprint>,
    /// None without sprints.
    pub recent_sprints: Option<Vec<SprintNumbers>>,
    pub agents_working: usize,
    pub working: Vec<AgentAtWork>,
    pub next: Vec<NamedTask>,
    pub last_done: Option<FinishedTask>,
    pub needs_you: NeedsYouCounts,
    /// The same, by Settings' scope (ATM-1094), for the counts the app shows.
    pub needs_you_by_scope: NeedsYouByScope,
    pub needs_you_tasks: Vec<TaskForYou>,
    pub needs_you_reviews: Vec<ReviewForYou>,
    pub git: GitLine,
    /// `meta.description`, capped.
    pub description: Option<String>,
    /// Its short name (`meta.key`), which the app's tabs are titled by (ATM-754).
    pub key: Option<ProjectKey>,
    pub last_activity: Option<Instant>,
    pub completions_14d: [u64; super::SUMMARY_DAYS],
    pub board: Board,
    /// The active sprint's board, all its finished tasks shown.
    pub board_active_sprint: Option<Board>,
    pub stats: CardStats,
    /// The overview's Progress tab (ATM-722).
    pub progress: ProgressOverview,
    pub inbox: InboxBadge,
    /// A store switch this clone can't follow yet (ADR-022 §9), which needs the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store_switch: Option<crate::store_switch::StoreSwitch>,
}
