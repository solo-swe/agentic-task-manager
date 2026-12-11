//! The project's own vocabulary lists as its record keeps them (`meta.statuses`, `meta.types`, `meta.priorities`):
//! an entry renamed where it is, or the whole list written for a project that was on the defaults.

use std::fmt;

use super::ProjectRecord;
use crate::ProjectInfo;
use crate::error::Result;
use crate::ids::{PriorityId, StatusId, TypeId};
use crate::project_info::{TermEntry, put};

/// The ID of an entry of one of the project's vocabularies: a status's, a type's or a priority's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TermId {
    Status(StatusId),
    Type(TypeId),
    Priority(PriorityId),
}

impl TermId {
    /// `text` as an entry's ID in `list`.
    ///
    /// # Errors
    /// A text that can't be that list's ID, as its type says.
    pub fn parse(list: VocabList, text: &str) -> Result<Self> {
        Ok(match list {
            VocabList::Status => Self::Status(StatusId::parse(text)?),
            VocabList::Type => Self::Type(TypeId::parse(text)?),
            VocabList::Priority => Self::Priority(PriorityId::parse(text)?),
        })
    }

    /// The vocabulary it is an entry of.
    #[must_use]
    pub const fn list(&self) -> VocabList {
        match self {
            Self::Status(_) => VocabList::Status,
            Self::Type(_) => VocabList::Type,
            Self::Priority(_) => VocabList::Priority,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Status(id) => id.as_str(),
            Self::Type(id) => id.as_str(),
            Self::Priority(id) => id.as_str(),
        }
    }
}

impl fmt::Display for TermId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Written as its text, as the vocabulary has it.
impl serde::Serialize for TermId {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// One of a project's vocabularies (T-500).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocabList {
    /// `meta.statuses`: a task's `status`.
    Status,
    /// `meta.types`: a task's `type`.
    Type,
    /// `meta.priorities`: a task's `priority`, and `meta.default_priority`.
    Priority,
}

impl VocabList {
    /// The list in `meta`.
    #[must_use]
    pub const fn meta_key(self) -> &'static str {
        match self {
            Self::Status => "statuses",
            Self::Type => "types",
            Self::Priority => "priorities",
        }
    }

    /// The task field that names an entry.
    #[must_use]
    pub const fn task_field(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Type => "type",
            Self::Priority => "priority",
        }
    }

    /// The project's own list, each entry in its place (none for one that isn't an object).
    pub(crate) fn of(self, info: &ProjectInfo) -> Option<&Vec<Option<TermEntry>>> {
        match self {
            Self::Status => info.statuses.as_ref(),
            Self::Type => info.types.as_ref(),
            Self::Priority => info.priorities.as_ref(),
        }
    }

    fn of_mut(self, info: &mut ProjectInfo) -> &mut Option<Vec<Option<TermEntry>>> {
        match self {
            Self::Status => &mut info.statuses,
            Self::Type => &mut info.types,
            Self::Priority => &mut info.priorities,
        }
    }
}

impl ProjectRecord {
    /// In the project's own `list`, the entry `from` is `to` (and labeled `label`, when given), in place: every
    /// other key of it, and every other entry, kept as they are (ATM-669, audit L5: rebuilt from `id`, `label` and
    /// `kind`, an entry lost the rest). False, and nothing changed, when the project has no such list of its own or
    /// `from` isn't an entry of it (the defaults are in effect). An entry that isn't an object is none to rename, and
    /// goes with the change.
    pub fn rename_term(&mut self, from: &TermId, to: &TermId, label: Option<&str>) -> bool {
        let (list, from, to) = (from.list(), from.as_str(), to.as_str());
        let Some(info) = self.info.as_mut() else {
            return false;
        };
        let Some(entry) = list
            .of_mut(info)
            .iter_mut()
            .flatten()
            .flatten()
            .find(|e| e.id() == Some(from))
        else {
            return false;
        };
        entry.set_id(to);
        if let Some(label) = label {
            entry.set_label(label);
        }
        // Changed, the list keeps the entries it could read (the vocabulary refuses one with others)
        if let Some(entries) = list.of_mut(info) {
            entries.retain(Option::is_some);
        }
        info.layout.forget(list.meta_key());
        true
    }

    /// The project's own `list` is `entries`, in that order: how a project on the defaults gets a list of its own.
    pub fn set_terms(&mut self, list: VocabList, entries: Vec<TermEntry>) {
        let info = self.info_mut();
        let entries = entries.into_iter().map(Some).collect();
        let mut slot = list.of_mut(info).take();
        put(&mut slot, &mut info.layout, list.meta_key(), entries);
        *list.of_mut(info) = slot;
    }

    /// A task without a priority counts as `priority` (`meta.default_priority`).
    pub fn set_default_priority(&mut self, priority: &PriorityId) {
        let info = self.info_mut();
        put(
            &mut info.default_priority,
            &mut info.layout,
            "default_priority",
            priority.to_string(),
        );
    }
}

#[cfg(test)]
mod tests;
