//! The coordination record's entries (docs/parallel-agents-design.md): a claim on a task, a completion, a task waiting in a
//! working copy, and a decision made in another. Each is read leniently ([`crate::stored`]): a field this atm doesn't
//! know is kept, a field of the wrong type reads as absent and is written back as it was, and an entry that isn't an
//! object reads as one with no fields.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Instant;
use crate::stored::{StoredLayout, lenient, lenient_elements, stored_record};

macro_rules! stored_entry {
    ($entry:ident) => {
        stored_record!($entry, Serialize);

        impl $entry {
            /// The entry as the store keeps it; one that isn't an object has no fields.
            #[must_use]
            pub fn from_value(stored: &Value) -> Self {
                match stored {
                    Value::Object(fields) => Self::of_stored(fields.clone()).unwrap_or_default(),
                    _ => Self::default(),
                }
            }

            /// The entry as the store keeps it.
            #[must_use]
            pub fn to_value(&self) -> Value {
                Value::Object(self.to_stored())
            }
        }
    };
}

/// An agent's claim on a task, from one working copy, until its lease runs out.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Claim {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    task: Option<String>,
    /// Who holds it; none for a claim taken without an actor.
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
    branch: Option<String>,
    /// The working copy's folder it was taken from, as atm writes a path.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    worktree: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    claimed_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    lease_expires_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    renewed_at: Option<Instant>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_entry!(Claim);

impl Claim {
    /// A claim taken at `claimed_at` until `lease_expires_at`, from the working copy at `worktree` on `branch`: stored
    /// with each of its fields, null for what it lacks.
    #[must_use]
    pub fn new(
        task: &str,
        agent: Option<&str>,
        (worktree, branch): (Option<&str>, Option<&str>),
        claimed_at: Instant,
        lease_expires_at: Instant,
    ) -> Self {
        Self::from_value(&json!({
            "task": task, "agent": agent, "branch": branch, "worktree": worktree,
            "claimed_at": claimed_at, "lease_expires_at": lease_expires_at,
        }))
    }

    #[must_use]
    pub fn task(&self) -> Option<&str> {
        self.task.as_deref()
    }

    /// Who holds it; none for a claim taken without an actor.
    #[must_use]
    pub fn agent(&self) -> Option<&str> {
        self.agent.as_deref()
    }

    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// The working copy's folder it was taken from.
    #[must_use]
    pub fn worktree(&self) -> Option<&str> {
        self.worktree.as_deref()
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
    pub fn holder(&self, now: Instant) -> Option<&str> {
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
        shown.layout.forget("lease_expires_at");
        shown.layout.forget("renewed_at");
        shown
    }
}

/// A task done in one working copy: so the loop doesn't hand it out again in another before the branches merge.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Completion {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    task: Option<String>,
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
    branch: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    worktree: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    completed_at: Option<Instant>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_entry!(Completion);

impl Completion {
    /// Done by `agent` at `completed_at`, in the working copy at `worktree` on `branch`: stored with each of its fields,
    /// null for what it lacks.
    #[must_use]
    pub fn new(
        task: &str,
        agent: Option<&str>,
        (worktree, branch): (Option<&str>, Option<&str>),
        completed_at: Instant,
    ) -> Self {
        Self::from_value(&json!({
            "task": task, "agent": agent, "branch": branch, "worktree": worktree, "completed_at": completed_at,
        }))
    }
}

/// What a waiting task's entry says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait<'a> {
    pub task: Option<&'a str>,
    pub status: Option<&'a str>,
    pub waiting_on: Option<&'a str>,
    pub questions: &'a [String],
    pub review_state: Option<&'a str>,
}

/// A task blocked or sent for review in one working copy (T-204), as the others see it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct WaitingEntry {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    task: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    status: Option<String>,
    /// Who it waits on (`user`, `reviewer`, an agent).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    waiting_on: Option<String>,
    /// The questions it asks, those that are texts.
    #[serde(default, deserialize_with = "lenient_elements")]
    questions: Vec<String>,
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
    worktree: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    branch: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    at: Option<Instant>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_entry!(WaitingEntry);

impl WaitingEntry {
    /// The task waiting as `wait` says, since `at`, in the working copy at `worktree` on `branch`: stored with each of
    /// its fields, null for what it lacks.
    #[must_use]
    pub fn new(wait: &Wait, (worktree, branch): (Option<&str>, Option<&str>), at: Instant) -> Self {
        Self::from_value(&json!({
            "task": wait.task, "status": wait.status, "waiting_on": wait.waiting_on, "questions": wait.questions,
            "review_state": wait.review_state, "worktree": worktree, "branch": branch, "at": at,
        }))
    }

    #[must_use]
    pub fn task(&self) -> Option<&str> {
        self.task.as_deref()
    }

    #[must_use]
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Who it waits on (`user`, `reviewer`, an agent).
    #[must_use]
    pub fn waiting_on(&self) -> Option<&str> {
        self.waiting_on.as_deref()
    }

    /// The questions it asks, those that are texts.
    pub fn questions(&self) -> impl Iterator<Item = &str> {
        self.questions.iter().map(String::as_str)
    }

    #[must_use]
    pub fn review_state(&self) -> Option<&str> {
        self.review_state.as_deref()
    }

    /// The working copy's folder it waits in.
    #[must_use]
    pub fn worktree(&self) -> Option<&str> {
        self.worktree.as_deref()
    }

    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// Since when it waits; none when its stamp is missing or isn't a time.
    #[must_use]
    pub fn at(&self) -> Option<Instant> {
        self.at
    }
}

/// A decision on a waiting task made in another working copy than the one it waits in, for that one to apply.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Resolution {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    task: Option<String>,
    /// The command that decided it (`approve`, `unblock`, …).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    command: Option<String>,
    /// The answers it gave, those that are texts.
    #[serde(default, deserialize_with = "lenient_elements")]
    answers: Vec<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    reason: Option<String>,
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
    /// The working copy's folder the task waits in, where it is applied.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    worktree: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_entry!(Resolution);

/// What was decided on a waiting task, and by whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision<'a> {
    pub task: &'a str,
    /// The command that decided it (`approve`, `unblock`, …).
    pub command: &'a str,
    pub answers: &'a [String],
    pub reason: Option<&'a str>,
    pub by: Option<&'a str>,
}

impl Resolution {
    /// `decision`, made at `at`, for the working copy at `worktree` the task waits in: stored with each of its fields,
    /// null for what it lacks.
    #[must_use]
    pub fn new(decision: &Decision, at: Instant, worktree: Option<&str>) -> Self {
        Self::from_value(&json!({
            "task": decision.task, "command": decision.command, "answers": decision.answers,
            "reason": decision.reason, "by": decision.by, "at": at, "worktree": worktree,
        }))
    }

    /// The command that decided it.
    #[must_use]
    pub fn command(&self) -> Option<&str> {
        self.command.as_deref()
    }

    /// The answers it gave, those that are texts.
    pub fn answers(&self) -> impl Iterator<Item = &str> {
        self.answers.iter().map(String::as_str)
    }

    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    #[must_use]
    pub fn by(&self) -> Option<&str> {
        self.by.as_deref()
    }

    /// The working copy's folder the task waits in, where it is applied.
    #[must_use]
    pub fn worktree(&self) -> Option<&str> {
        self.worktree.as_deref()
    }
}

#[cfg(test)]
mod tests;
