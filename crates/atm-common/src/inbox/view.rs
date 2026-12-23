//! An inbox item as atm gives it out (docs/inbox-design.md §5): after a move, named with its project's key; where it
//! is listed and shown, also with what the tasks it became are now and where its thread stands. None of that is
//! stored: the file keeps the item alone.

use serde::{Serialize, Serializer};

use super::{InboxItem, ReplyKind, item_key};
use crate::vocabulary::Kind;
use crate::{
    Actor, Instant, ProjectKey, ProjectReference, ReplyId, SprintId, StatusId, TaskHandle,
};

/// What a task an injected item became is now (ATM-773).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(untagged)]
pub enum TaskState {
    /// A task of the item's own project, its archive included.
    Own {
        key: TaskHandle,
        found: bool,
        name: String,
        status: Option<StatusId>,
        /// Its status's kind; an archived task is done, unless skipped.
        kind: Option<Kind>,
        archived: bool,
        /// Its sprint, when it is in one (ATM-798).
        #[serde(skip_serializing_if = "Option::is_none")]
        sprint: Option<SprintId>,
    },
    /// A task of another registered project, read as that project has it (ADR-007 §7).
    Elsewhere {
        key: TaskHandle,
        found: bool,
        /// That project's name.
        project: Option<String>,
        name: Option<String>,
        status: Option<StatusId>,
        kind: Option<Kind>,
        archived: bool,
    },
    /// No task atm can find by that key.
    Missing { key: TaskHandle, found: bool },
}

impl TaskState {
    /// A key no task is found by.
    #[must_use]
    pub fn missing(key: &TaskHandle) -> Self {
        Self::Missing {
            key: key.clone(),
            found: false,
        }
    }

    /// The key the item names the task by.
    #[must_use]
    pub fn key(&self) -> &TaskHandle {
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
    pub fn status(&self) -> Option<&StatusId> {
        match self {
            Self::Own { status, .. } | Self::Elsewhere { status, .. } => status.as_ref(),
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
    /// Its ID in the thread (`r3`); none when the file gives none that is one.
    pub id: Option<ReplyId>,
    /// What it is; none for a kind this atm doesn't know.
    pub kind: Option<ReplyKind>,
    pub by: Option<Actor>,
    /// When it was written; none when the file's stamp isn't a time.
    pub at: Option<Instant>,
    pub body: String,
    /// The question an answer answers.
    pub answers: Option<ReplyId>,
    /// The project it came from, when that isn't the item's own.
    pub from_project: Option<ProjectReference>,
    /// For a question: whether no answer names it yet.
    pub open: bool,
}

/// An item after a move: as the file has it now, and its name.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangedItem {
    pub item: InboxItem,
    /// The project's key, which names the item (`ATM-IN-15`, ATM-831); none in a project without one.
    pub project_key: Option<ProjectKey>,
}

impl ChangedItem {
    /// How the item is named: `ATM-IN-15`, or `IN-15` in a project without a key.
    #[must_use]
    pub fn key(&self) -> String {
        item_key(self.project_key.as_ref(), self.item.number())
    }
}

/// An item as a command that changed it gives it out: the file's fields, then its name with its project's key (`key`,
/// `ATM-IN-15`, ATM-831), which is derived and never stored.
#[derive(Serialize)]
struct NamedItem<'a> {
    #[serde(flatten)]
    item: &'a InboxItem,
    key: String,
}

impl Serialize for ChangedItem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        NamedItem {
            item: &self.item,
            key: self.key(),
        }
        .serialize(serializer)
    }
}

/// An item where it is listed and shown: named, with what its tasks are now and where its thread stands.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownItem {
    pub item: InboxItem,
    /// The project's key, which names the item; none in a project without one.
    pub project_key: Option<ProjectKey>,
    /// What each task it became is now, in the order it names them; none for an item with no tasks, or where they
    /// weren't read.
    pub task_states: Option<Vec<TaskState>>,
}

impl ShownItem {
    /// How the item is named: `ATM-IN-15`, or `IN-15` in a project without a key.
    #[must_use]
    pub fn key(&self) -> String {
        item_key(self.project_key.as_ref(), self.item.number())
    }
}

/// An item where atm lists and shows it, none of it stored but the item: the file's fields with each question's
/// `open`, its `key`, its `task_states` when they were read (ATM-773), and where its thread stands (ATM-810).
#[derive(Serialize)]
struct ItemPage<'a> {
    #[serde(flatten)]
    item: InboxItem,
    key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    task_states: Option<&'a [TaskState]>,
    waiting_on_requester: bool,
    open_questions: Vec<ReplyId>,
}

impl Serialize for ShownItem {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ItemPage {
            item: self.item.with_open_questions(),
            key: self.key(),
            task_states: self.task_states.as_deref(),
            waiting_on_requester: self.item.waits_on_requester(),
            open_questions: self.item.open_questions(),
        }
        .serialize(serializer)
    }
}

// Their TypeScript types, as their `Serialize` writes them
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "ChangedItem")]
    struct ServedChangedItem {
        #[serde(flatten)]
        item: InboxItem,
        key: String,
    }
    impl specta::Type for ChangedItem {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedChangedItem as specta::Type>::definition(types)
        }
    }
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "ShownItem")]
    struct ServedShownItem {
        #[serde(flatten)]
        item: InboxItem,
        key: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[specta(type = Vec<TaskState>)]
        task_states: Option<Vec<TaskState>>,
        waiting_on_requester: bool,
        open_questions: Vec<ReplyId>,
    }
    impl specta::Type for ShownItem {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedShownItem as specta::Type>::definition(types)
        }
    }
};

#[cfg(test)]
mod tests;
