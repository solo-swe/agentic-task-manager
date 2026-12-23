//! The coordination record's entries (docs/parallel-agents-design.md): a claim on a task, a completion, a task waiting in a
//! working copy, and a decision made in another. Each is read leniently ([`crate::json_record`]): a field of the wrong
//! type reads as absent. An entry that isn't an object is the coordination record's to read as one with no fields. An
//! entry is written with the fields it has, in their order.

use serde::{Deserialize, Serialize};

use crate::json_record::{lenient, lenient_elements};
use crate::task::{Answer, BlockedOn, NoteText, Question, ReviewState};
use crate::{Actor, BranchName, Instant, StatusId, TaskId, WorktreePath};

/// An agent's claim on a task, from one working copy, until its lease runs out.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, specta::Type)]
pub struct Claim {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = TaskId)]
    task: Option<TaskId>,
    /// Who holds it; none for a claim taken without an actor.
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
    #[specta(type = BranchName)]
    branch: Option<BranchName>,
    /// The working copy's folder it was taken from, as atm writes a path.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = WorktreePath)]
    worktree: Option<WorktreePath>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    claimed_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    lease_expires_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    renewed_at: Option<Instant>,
}

impl Claim {
    /// A claim taken at `claimed_at` until `lease_expires_at`, from the working copy at `worktree` on `branch`.
    #[must_use]
    pub fn new(
        task: &TaskId,
        agent: Option<&Actor>,
        (worktree, branch): (Option<&WorktreePath>, Option<&BranchName>),
        claimed_at: Instant,
        lease_expires_at: Instant,
    ) -> Self {
        Self {
            task: Some(task.clone()),
            agent: agent.cloned(),
            branch: branch.cloned(),
            worktree: worktree.cloned(),
            claimed_at: Some(claimed_at),
            lease_expires_at: Some(lease_expires_at),
            renewed_at: None,
        }
    }

    #[must_use]
    pub fn task(&self) -> Option<&TaskId> {
        self.task.as_ref()
    }

    /// Who holds it; none for a claim taken without an actor.
    #[must_use]
    pub fn agent(&self) -> Option<&Actor> {
        self.agent.as_ref()
    }

    #[must_use]
    pub fn branch(&self) -> Option<&BranchName> {
        self.branch.as_ref()
    }

    /// The working copy's folder it was taken from.
    #[must_use]
    pub fn worktree(&self) -> Option<&WorktreePath> {
        self.worktree.as_ref()
    }

    /// When it was taken; none when its stamp is missing or isn't a time.
    #[must_use]
    pub fn claimed_at(&self) -> Option<Instant> {
        self.claimed_at
    }

    /// When its lease runs out; none when its stamp is missing or isn't a time.
    #[must_use]
    pub fn lease_expires_at(&self) -> Option<Instant> {
        self.lease_expires_at
    }

    /// When its lease was last renewed; none before its first renewal.
    #[must_use]
    pub fn renewed_at(&self) -> Option<Instant> {
        self.renewed_at
    }

    /// Whether its lease still runs at `now`; a claim without a readable lease has run out.
    #[must_use]
    pub fn runs_at(&self, now: Instant) -> bool {
        self.lease_expires_at.is_some_and(|until| until > now)
    }

    /// Its agent while its lease runs at `now`; none once it has run out, or for a claim without an agent.
    #[must_use]
    pub fn holder(&self, now: Instant) -> Option<&Actor> {
        if self.runs_at(now) {
            self.agent()
        } else {
            None
        }
    }

    /// Its lease runs until `until` now, renewed at `at`.
    pub fn renew(&mut self, until: Instant, at: Instant) {
        self.lease_expires_at = Some(until);
        self.renewed_at = Some(at);
    }

    /// The claim as a page shows it: without its lease's end and its last renewal, which a renewal moves.
    #[must_use]
    pub fn without_lease(&self) -> Self {
        let mut shown = self.clone();
        (shown.lease_expires_at, shown.renewed_at) = (None, None);
        shown
    }
}

/// A task done in one working copy: so the loop doesn't hand it out again in another before the branches merge.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Completion {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    task: Option<TaskId>,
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
    branch: Option<BranchName>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    worktree: Option<WorktreePath>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    completed_at: Option<Instant>,
}

impl Completion {
    /// Done by `agent` at `completed_at`, in the working copy at `worktree` on `branch`.
    #[must_use]
    pub fn new(
        task: &TaskId,
        agent: Option<&Actor>,
        (worktree, branch): (Option<&WorktreePath>, Option<&BranchName>),
        completed_at: Instant,
    ) -> Self {
        Self {
            task: Some(task.clone()),
            agent: agent.cloned(),
            branch: branch.cloned(),
            worktree: worktree.cloned(),
            completed_at: Some(completed_at),
        }
    }
}

/// What a waiting task's entry says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait<'a> {
    pub task: Option<&'a TaskId>,
    pub status: Option<&'a StatusId>,
    pub waiting_on: Option<BlockedOn>,
    pub questions: &'a [Question],
    pub review_state: Option<ReviewState>,
}

/// A task blocked or sent for review in one working copy (T-204), as the others see it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct WaitingEntry {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    task: Option<TaskId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    status: Option<StatusId>,
    /// Who it waits on, as the task does.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    waiting_on: Option<BlockedOn>,
    /// The questions it asks, those that are texts a question may be.
    #[serde(
        default,
        deserialize_with = "lenient_elements",
        skip_serializing_if = "Vec::is_empty"
    )]
    questions: Vec<Question>,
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
    worktree: Option<WorktreePath>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    branch: Option<BranchName>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    at: Option<Instant>,
}

impl WaitingEntry {
    /// The task waiting as `wait` says, since `at`, in the working copy at `worktree` on `branch`.
    #[must_use]
    pub fn new(
        wait: &Wait,
        (worktree, branch): (Option<&WorktreePath>, Option<&BranchName>),
        at: Instant,
    ) -> Self {
        Self {
            task: wait.task.cloned(),
            status: wait.status.cloned(),
            waiting_on: wait.waiting_on,
            questions: wait.questions.to_vec(),
            review_state: wait.review_state,
            worktree: worktree.cloned(),
            branch: branch.cloned(),
            at: Some(at),
        }
    }

    #[must_use]
    pub fn task(&self) -> Option<&TaskId> {
        self.task.as_ref()
    }

    /// Its status there; none when that is no status's ID.
    #[must_use]
    pub fn status(&self) -> Option<&StatusId> {
        self.status.as_ref()
    }

    /// Who it waits on.
    #[must_use]
    pub fn waiting_on(&self) -> Option<BlockedOn> {
        self.waiting_on
    }

    /// The questions it asks, those that are texts a question may be.
    pub fn questions(&self) -> impl Iterator<Item = &Question> {
        self.questions.iter()
    }

    #[must_use]
    pub fn review_state(&self) -> Option<ReviewState> {
        self.review_state
    }

    /// The working copy's folder it waits in.
    #[must_use]
    pub fn worktree(&self) -> Option<&WorktreePath> {
        self.worktree.as_ref()
    }

    #[must_use]
    pub fn branch(&self) -> Option<&BranchName> {
        self.branch.as_ref()
    }

    /// Since when it waits; none when its stamp is missing or isn't a time.
    #[must_use]
    pub fn at(&self) -> Option<Instant> {
        self.at
    }
}

/// A decision on a waiting task made in another working copy than the one it waits in, for that one to apply.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Resolution {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    task: Option<TaskId>,
    /// The command that decided it (`approve`, `unblock`, …).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    command: Option<String>,
    /// The answers it gave, those that are texts an answer may be.
    #[serde(
        default,
        deserialize_with = "lenient_elements",
        skip_serializing_if = "Vec::is_empty"
    )]
    answers: Vec<Answer>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    reason: Option<NoteText>,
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
    /// The working copy's folder the task waits in, where it is applied.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    worktree: Option<WorktreePath>,
}

/// What was decided on a waiting task, and by whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision<'a> {
    pub task: &'a TaskId,
    /// The command that decided it (`approve`, `unblock`, …).
    pub command: &'a str,
    pub answers: &'a [Answer],
    pub reason: Option<&'a NoteText>,
    pub by: Option<&'a Actor>,
}

impl Resolution {
    /// `decision`, made at `at`, for the working copy at `worktree` the task waits in.
    #[must_use]
    pub fn new(decision: &Decision, at: Instant, worktree: Option<&WorktreePath>) -> Self {
        Self {
            task: Some(decision.task.clone()),
            command: Some(decision.command.to_string()),
            answers: decision.answers.to_vec(),
            reason: decision.reason.cloned(),
            by: decision.by.cloned(),
            at: Some(at),
            worktree: worktree.cloned(),
        }
    }

    /// The command that decided it.
    #[must_use]
    pub fn command(&self) -> Option<&str> {
        self.command.as_deref()
    }

    /// The answers it gave, those that are texts an answer may be.
    pub fn answers(&self) -> impl Iterator<Item = &Answer> {
        self.answers.iter()
    }

    /// Why it was decided, when that is a text a note may say.
    #[must_use]
    pub fn reason(&self) -> Option<&NoteText> {
        self.reason.as_ref()
    }

    #[must_use]
    pub fn by(&self) -> Option<&Actor> {
        self.by.as_ref()
    }

    /// The working copy's folder the task waits in, where it is applied.
    #[must_use]
    pub fn worktree(&self) -> Option<&WorktreePath> {
        self.worktree.as_ref()
    }
}

#[cfg(test)]
mod tests;
