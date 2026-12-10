//! The coordination record's entries (docs/parallel-agents-design.md): a claim on a task, a completion, a task waiting in a
//! working copy, and a decision made in another. Each owns its stored object, so a field this atm doesn't know is kept;
//! a field of the wrong type reads as absent, and an entry that isn't an object reads as one with no fields.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::Instant;

/// The stored object of an entry, or no fields for one that isn't an object.
fn fields_of(stored: &Value) -> Map<String, Value> {
    stored.as_object().cloned().unwrap_or_default()
}

fn text<'a>(fields: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    fields.get(name).and_then(Value::as_str)
}

/// A field's time; none when it is missing or isn't one.
fn instant(fields: &Map<String, Value>, name: &str) -> Option<Instant> {
    text(fields, name).and_then(Instant::parse)
}

macro_rules! stored_entry {
    ($entry:ident) => {
        impl $entry {
            /// The entry as the store keeps it; one that isn't an object has no fields.
            #[must_use]
            pub fn from_value(stored: &Value) -> Self {
                Self {
                    fields: fields_of(stored),
                }
            }

            /// The entry as the store keeps it.
            #[must_use]
            pub fn to_value(&self) -> Value {
                Value::Object(self.fields.clone())
            }
        }

        impl Serialize for $entry {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.fields.serialize(serializer)
            }
        }
    };
}

/// An agent's claim on a task, from one working copy, until its lease runs out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Claim {
    fields: Map<String, Value>,
}

stored_entry!(Claim);

impl Claim {
    /// A claim taken at `claimed_at` until `lease_expires_at`, from the working copy at `worktree` on `branch`.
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
        text(&self.fields, "task")
    }

    /// Who holds it; none for a claim taken without an actor.
    #[must_use]
    pub fn agent(&self) -> Option<&str> {
        text(&self.fields, "agent")
    }

    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        text(&self.fields, "branch")
    }

    /// The working copy's folder it was taken from.
    #[must_use]
    pub fn worktree(&self) -> Option<&str> {
        text(&self.fields, "worktree")
    }

    /// When it was taken; none when its stamp is missing or isn't a time.
    #[must_use]
    pub fn claimed_at(&self) -> Option<Instant> {
        instant(&self.fields, "claimed_at")
    }

    /// When its lease runs out; none when its stamp is missing or isn't a time.
    #[must_use]
    pub fn lease_expires_at(&self) -> Option<Instant> {
        instant(&self.fields, "lease_expires_at")
    }

    /// When its lease was last renewed; none before its first renewal.
    #[must_use]
    pub fn renewed_at(&self) -> Option<Instant> {
        instant(&self.fields, "renewed_at")
    }

    /// Whether its lease still runs at `now`; a claim without a readable lease has run out.
    #[must_use]
    pub fn runs_at(&self, now: Instant) -> bool {
        self.lease_expires_at().is_some_and(|until| until > now)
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
        self.fields.insert("lease_expires_at".into(), json!(until));
        self.fields.insert("renewed_at".into(), json!(at));
    }

    /// The claim as a page shows it: without its lease's end and its last renewal, which a renewal moves.
    #[must_use]
    pub fn without_lease(&self) -> Self {
        let mut fields = self.fields.clone();
        fields.shift_remove("lease_expires_at");
        fields.shift_remove("renewed_at");
        Self { fields }
    }
}

/// A task done in one working copy: so the loop doesn't hand it out again in another before the branches merge.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Completion {
    fields: Map<String, Value>,
}

stored_entry!(Completion);

impl Completion {
    /// Done by `agent` at `completed_at`, in the working copy at `worktree` on `branch`.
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
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaitingEntry {
    fields: Map<String, Value>,
}

stored_entry!(WaitingEntry);

impl WaitingEntry {
    /// The task waiting as `wait` says, since `at`, in the working copy at `worktree` on `branch`.
    #[must_use]
    pub fn new(wait: &Wait, (worktree, branch): (Option<&str>, Option<&str>), at: Instant) -> Self {
        Self::from_value(&json!({
            "task": wait.task, "status": wait.status, "waiting_on": wait.waiting_on, "questions": wait.questions,
            "review_state": wait.review_state, "worktree": worktree, "branch": branch, "at": at,
        }))
    }

    #[must_use]
    pub fn task(&self) -> Option<&str> {
        text(&self.fields, "task")
    }

    #[must_use]
    pub fn status(&self) -> Option<&str> {
        text(&self.fields, "status")
    }

    /// Who it waits on (`user`, `reviewer`, an agent).
    #[must_use]
    pub fn waiting_on(&self) -> Option<&str> {
        text(&self.fields, "waiting_on")
    }

    /// The questions it asks, those that are texts.
    pub fn questions(&self) -> impl Iterator<Item = &str> {
        self.fields
            .get("questions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    #[must_use]
    pub fn review_state(&self) -> Option<&str> {
        text(&self.fields, "review_state")
    }

    /// The working copy's folder it waits in.
    #[must_use]
    pub fn worktree(&self) -> Option<&str> {
        text(&self.fields, "worktree")
    }

    #[must_use]
    pub fn branch(&self) -> Option<&str> {
        text(&self.fields, "branch")
    }

    /// Since when it waits; none when its stamp is missing or isn't a time.
    #[must_use]
    pub fn at(&self) -> Option<Instant> {
        instant(&self.fields, "at")
    }
}

/// A decision on a waiting task made in another working copy than the one it waits in, for that one to apply.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resolution {
    fields: Map<String, Value>,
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
    /// `decision`, made at `at`, for the working copy at `worktree` the task waits in.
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
        text(&self.fields, "command")
    }

    /// The answers it gave, those that are texts.
    pub fn answers(&self) -> impl Iterator<Item = &str> {
        self.fields
            .get("answers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        text(&self.fields, "reason")
    }

    #[must_use]
    pub fn by(&self) -> Option<&str> {
        text(&self.fields, "by")
    }

    /// The working copy's folder the task waits in, where it is applied.
    #[must_use]
    pub fn worktree(&self) -> Option<&str> {
        text(&self.fields, "worktree")
    }
}

#[cfg(test)]
mod tests;
