//! An inbox item as atm gives it out (docs/inbox-design.md §5): after a move, named with its project's key; where it
//! is listed and shown, also with what the tasks it became are now and where its thread stands. None of that is
//! stored: the file keeps the item alone.

use serde::{Serialize, Serializer};
use serde_json::Value;

use super::{InboxItem, ReplyKind, item_key};
use crate::Instant;

/// What a task an injected item became is now (ATM-773).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum TaskState {
    /// A task of the item's own project, its archive included.
    Own {
        key: String,
        found: bool,
        name: String,
        status: Option<String>,
        /// Its status's kind; an archived task is done, unless skipped.
        kind: Option<String>,
        archived: bool,
        /// Its sprint, when it is in one (ATM-798).
        #[serde(skip_serializing_if = "Option::is_none")]
        sprint: Option<String>,
    },
    /// A task of another registered project, read as that project has it (ADR-007 §7).
    Elsewhere {
        key: String,
        found: bool,
        /// That project's name.
        project: Option<String>,
        name: Option<String>,
        status: Option<String>,
        kind: Option<String>,
        archived: bool,
    },
    /// No task atm can find by that key.
    Missing { key: String, found: bool },
}

impl TaskState {
    /// A key no task is found by.
    #[must_use]
    pub fn missing(key: &str) -> Self {
        Self::Missing {
            key: key.to_string(),
            found: false,
        }
    }

    /// The key the item names the task by.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::Own { key, .. } | Self::Elsewhere { key, .. } | Self::Missing { key, .. } => key,
        }
    }

    /// Whether a task was found by the key.
    #[must_use]
    pub fn found(&self) -> bool {
        !matches!(self, Self::Missing { .. })
    }

    /// The task's status, when it was found and has one.
    #[must_use]
    pub fn status(&self) -> Option<&str> {
        match self {
            Self::Own { status, .. } | Self::Elsewhere { status, .. } => status.as_deref(),
            Self::Missing { .. } => None,
        }
    }

    /// The task's name, when it was found and has one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Own { name, .. } => Some(name),
            Self::Elsewhere { name, .. } => name.as_deref(),
            Self::Missing { .. } => None,
        }
    }

    /// Whether the task was found in an archive.
    #[must_use]
    pub fn archived(&self) -> bool {
        match self {
            Self::Own { archived, .. } | Self::Elsewhere { archived, .. } => *archived,
            Self::Missing { .. } => false,
        }
    }
}

/// One reply of an item's thread, as it reads now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadReply {
    /// Its ID in the thread: `r3`.
    pub id: String,
    /// What it is; none for a kind this atm doesn't know.
    pub kind: Option<ReplyKind>,
    pub by: String,
    /// When it was written; none when the file's stamp isn't a time.
    pub at: Option<Instant>,
    pub body: String,
    /// The question an answer answers.
    pub answers: Option<String>,
    /// The project it came from, when that isn't the item's own.
    pub from_project: Option<String>,
    /// For a question: whether no answer names it yet.
    pub open: bool,
}

/// An item after a move: as the file has it now, and its name.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangedItem {
    pub item: InboxItem,
    /// The project's key, which names the item (`ATM-IN-15`, ATM-831); none in a project without one.
    pub project_key: Option<String>,
}

impl ChangedItem {
    /// How the item is named: `ATM-IN-15`, or `IN-15` in a project without a key.
    #[must_use]
    pub fn key(&self) -> String {
        item_key(self.project_key.as_deref(), self.item.number())
    }

    /// The item as it is served: the file's fields, and its `key`.
    #[must_use]
    pub fn to_value(&self) -> Value {
        self.item.named(self.project_key.as_deref())
    }
}

impl Serialize for ChangedItem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

/// An item where it is listed and shown: named, with what its tasks are now and where its thread stands.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownItem {
    pub item: InboxItem,
    /// The project's key, which names the item; none in a project without one.
    pub project_key: Option<String>,
    /// What each task it became is now, in the order it names them; none for an item with no tasks, or where they
    /// weren't read.
    pub task_states: Option<Vec<TaskState>>,
}

impl ShownItem {
    /// How the item is named: `ATM-IN-15`, or `IN-15` in a project without a key.
    #[must_use]
    pub fn key(&self) -> String {
        item_key(self.project_key.as_deref(), self.item.number())
    }

    /// The item as it is served: the file's fields, its `key`, its `task_states` when they were read, each
    /// question's `open`, and its `waiting_on_requester` and `open_questions`.
    ///
    /// # Panics
    /// Never: a task's state holds texts and flags only, which always serialize.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let states = self.task_states.as_ref().map(|states| {
            states
                .iter()
                .map(|state| serde_json::to_value(state).expect("texts and flags serialize"))
                .collect()
        });
        self.item.served(self.project_key.as_deref(), states)
    }
}

impl Serialize for ShownItem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
