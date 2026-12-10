//! What a person or an agent writes on a task: a new task drafted from what they gave, and the fields `atm task edit`
//! changes, each named by [`TextField`] or [`ListField`], never by its stored name, and its sprint and release. Whether
//! a value is allowed (a type of the project's, a label's shape, a task that exists) is the editing rules' to check
//! (atm-lib's `edit`); these write it.

use super::writing::named;
use super::{HistoryEntry, Task};
use crate::ids::{ReleaseId, SprintId, StatusId};
use crate::json_record::Layout;
use crate::{Actor, Instant};

/// A field of a task that holds one text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    /// Its name.
    Name,
    /// Its description.
    Description,
    /// Its type.
    Type,
    /// Its own priority.
    Priority,
    /// Its own review mode.
    ReviewMode,
    /// Who its work is done together with.
    With,
}

impl TextField {
    /// The field's name in the task file, which the commands report a change by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Description => "description",
            Self::Type => "type",
            Self::Priority => "priority",
            Self::ReviewMode => "review",
            Self::With => "with",
        }
    }
}

/// A field of a task that holds a list of texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListField {
    /// The files its work touches.
    Files,
    /// Its labels.
    Labels,
    /// The requirements it meets.
    Requirements,
    /// The use cases it serves.
    UseCases,
    /// The components it belongs to.
    Components,
    /// The tasks it is related to.
    Related,
    /// The tasks it waits for.
    Dependencies,
}

impl ListField {
    /// The field's name in the task file, which the commands report a change by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Labels => "labels",
            Self::Requirements => "requirements",
            Self::UseCases => "use_cases",
            Self::Components => "components",
            Self::Related => "related",
            Self::Dependencies => "dependencies",
        }
    }
}

/// The name a field written as `release` is reported by.
const RELEASE: &str = "release";

impl Task {
    /// The text field, and the task's layout beside it.
    fn text_field(&mut self, field: TextField) -> (&mut Option<String>, &mut Layout) {
        let slot = match field {
            TextField::Name => &mut self.name,
            TextField::Description => &mut self.description,
            TextField::Type => &mut self.type_id,
            TextField::Priority => &mut self.priority,
            TextField::ReviewMode => &mut self.review_mode,
            TextField::With => &mut self.with,
        };
        (slot, &mut self.layout)
    }

    /// The list field, and the task's layout beside it.
    fn list_field(&mut self, field: ListField) -> (&mut Option<Vec<String>>, &mut Layout) {
        let slot = match field {
            ListField::Files => &mut self.files,
            ListField::Labels => &mut self.labels,
            ListField::Requirements => &mut self.requirements,
            ListField::UseCases => &mut self.use_cases,
            ListField::Components => &mut self.components,
            ListField::Related => &mut self.related,
            ListField::Dependencies => &mut self.dependencies,
        };
        (slot, &mut self.layout)
    }

    /// The list field's entries: none when the task has none, or holds something else there.
    #[must_use]
    pub fn list(&self, field: ListField) -> &[String] {
        let list = match field {
            ListField::Files => &self.files,
            ListField::Labels => &self.labels,
            ListField::Requirements => &self.requirements,
            ListField::UseCases => &self.use_cases,
            ListField::Components => &self.components,
            ListField::Related => &self.related,
            ListField::Dependencies => &self.dependencies,
        };
        list.as_deref().unwrap_or_default()
    }

    /// A new task called `name`, its ID still to come ([`Task::set_id`] puts it first, where the task file has it).
    #[must_use]
    pub fn draft(name: &str) -> Self {
        let mut task = Self::new();
        task.layout.place("id");
        Self::put(&mut task.name, &mut task.layout, "name", name.to_string());
        task
    }

    /// Its ID becomes `id`.
    pub fn set_id(&mut self, id: &str) {
        Self::put(&mut self.id, &mut self.layout, "id", id.to_string());
    }

    /// Its number in its project becomes `number`.
    pub fn set_number(&mut self, number: u64) {
        Self::put(&mut self.number, &mut self.layout, "number", number);
    }

    /// Its key is `key` where it is served, right after its ID: worked out, never stored ([`crate::keys::with_key`]).
    /// A key it carried is replaced; a task without an ID carries none.
    pub(crate) fn set_key(&mut self, key: String) {
        Self::take(&mut self.key, &mut self.layout, "key");
        if self.layout.had("id") {
            self.key = Some(key);
            self.layout.place_after("key", "id");
        }
    }

    /// Created at `at`, by `by` when someone is named: its first change too.
    pub fn mark_created(&mut self, at: Instant, by: Option<&Actor>) {
        let layout = &mut self.layout;
        Self::put(&mut self.created_at, layout, "created_at", at);
        Self::put(&mut self.updated_at, layout, "updated_at", at);
        if let Some(by) = named(by) {
            Self::put(&mut self.created_by, layout, "created_by", by.clone());
            Self::put(&mut self.updated_by, layout, "updated_by", by);
        }
    }

    /// The text field becomes `value`. Whether that changed it.
    pub fn set(&mut self, field: TextField, value: &str) -> bool {
        let (slot, layout) = self.text_field(field);
        if slot.as_deref() == Some(value) {
            return false;
        }
        Self::put(slot, layout, field.name(), value.to_string());
        true
    }

    /// The text field goes. Whether the task had it.
    pub fn unset(&mut self, field: TextField) -> bool {
        let (slot, layout) = self.text_field(field);
        Self::take(slot, layout, field.name())
    }

    /// What the text field holds when it is `from` becomes `to` (something the project renamed: a type, a priority).
    /// Whether it did.
    pub fn rename(&mut self, field: TextField, from: &str, to: &str) -> bool {
        let (slot, layout) = self.text_field(field);
        if slot.as_deref() != Some(from) {
            return false;
        }
        Self::put(slot, layout, field.name(), to.to_string());
        true
    }

    /// Its own release becomes `release`. Whether that changed it.
    pub fn set_release(&mut self, release: &ReleaseId) -> bool {
        if self.release.as_ref() == Some(release) {
            return false;
        }
        Self::put(
            &mut self.release,
            &mut self.layout,
            RELEASE,
            release.clone(),
        );
        true
    }

    /// Its own release goes (its sprint's applies). Whether it had one.
    pub fn unset_release(&mut self) -> bool {
        Self::take(&mut self.release, &mut self.layout, RELEASE)
    }

    /// Its own release, when it is `from`, becomes `to` (a release the project renamed). Whether it did.
    pub fn rename_release(&mut self, from: &ReleaseId, to: &ReleaseId) -> bool {
        if self.release.as_ref() != Some(from) {
            return false;
        }
        Self::put(&mut self.release, &mut self.layout, RELEASE, to.clone());
        true
    }

    /// Its status, when it is `from` (as the file has it), becomes `to` (a status the project renamed). Whether it did.
    pub fn rename_status(&mut self, from: &str, to: &StatusId) -> bool {
        if self.status() != Some(from) {
            return false;
        }
        self.set_status(to);
        true
    }

    /// The list field becomes `entries`.
    pub fn set_list(&mut self, field: ListField, entries: Vec<String>) {
        let (slot, layout) = self.list_field(field);
        Self::put(slot, layout, field.name(), entries);
    }

    /// `atm task edit`'s change to the list field: the entries in `remove` go, then those in `add` it didn't hold come
    /// last, in their order. A field that isn't a list is read as an empty one. Whether that changed it; a list left
    /// as it was isn't written.
    pub fn edit_list(&mut self, field: ListField, add: &[String], remove: &[String]) -> bool {
        let current = self.list(field);
        let mut updated: Vec<String> = current
            .iter()
            .filter(|entry| !remove.contains(entry))
            .cloned()
            .collect();
        updated.extend(add.iter().filter(|a| !current.contains(a)).cloned());
        if updated == current {
            return false;
        }
        self.set_list(field, updated);
        true
    }

    /// `entry` is added at the end of the list field, unless it holds it: a field that isn't a list becomes one with
    /// `entry` alone. Whether it was added.
    pub fn add_to(&mut self, field: ListField, entry: &str) -> bool {
        if self.list(field).iter().any(|e| e == entry) {
            return false;
        }
        let mut entries = self.list(field).to_vec();
        entries.push(entry.to_string());
        self.set_list(field, entries);
        true
    }

    /// Every `entry` leaves the list field; the field goes when that empties it. Whether it held one.
    pub fn remove_from(&mut self, field: ListField, entry: &str) -> bool {
        let (slot, layout) = self.list_field(field);
        let Some(entries) = slot.as_mut() else {
            return false;
        };
        let before = entries.len();
        entries.retain(|e| e != entry);
        let removed = entries.len() < before;
        if removed {
            layout.place(field.name());
        }
        self.drop_empty_list(field);
        removed
    }

    /// The list field's entry `from` becomes `to`, where it is (a label or a component the project renamed); a task
    /// that held both keeps the first of the two. Whether it held `from`.
    pub fn rename_in(&mut self, field: ListField, from: &str, to: &str) -> bool {
        let (slot, layout) = self.list_field(field);
        let Some(entries) = slot
            .as_mut()
            .filter(|e| e.iter().any(|entry| entry == from))
        else {
            return false;
        };
        for entry in entries.iter_mut().filter(|e| *e == from) {
            *entry = to.to_string();
        }
        let mut kept = false;
        entries.retain(|entry| entry != to || !std::mem::replace(&mut kept, true));
        layout.place(field.name());
        true
    }

    /// The sprint called `from` (in any case) is called `to` now: on the task, and in its history. Whether it named it.
    pub fn rename_sprint(&mut self, from: &str, to: &SprintId) -> bool {
        let mut changed = false;
        if self.sprint.as_ref().is_some_and(|s| s.is_named(from)) {
            Self::put(&mut self.sprint, &mut self.layout, "sprint", to.clone());
            changed = true;
        }
        for entry in self.sprint_history.iter_mut().flatten() {
            if entry.sprint().is_some_and(|s| s.is_named(from)) {
                entry.rename_sprint(to.clone());
                changed = true;
            }
        }
        changed
    }

    /// In `sprint`, or in the backlog (`None`), from `at`. Every change ends the open `sprint_history` entry and, for
    /// a sprint, starts a new one (SR-2.5). Whether anything changed.
    pub fn set_sprint(&mut self, sprint: Option<&SprintId>, at: Instant) -> bool {
        if self.sprint.as_ref() == sprint && (sprint.is_some() || !self.layout.had("sprint")) {
            return false;
        }
        let history = self.sprint_history.get_or_insert_with(Vec::new);
        self.layout.place("sprint_history");
        for entry in history.iter_mut().filter(|entry| entry.is_open()) {
            entry.end(at);
        }
        match sprint {
            None => {
                Self::take(&mut self.sprint, &mut self.layout, "sprint");
            }
            Some(sprint) => {
                Self::put(&mut self.sprint, &mut self.layout, "sprint", sprint.clone());
                history.push(HistoryEntry::stay(sprint.clone(), at));
            }
        }
        if history.is_empty() {
            Self::take(&mut self.sprint_history, &mut self.layout, "sprint_history");
        }
        true
    }

    /// The list field goes when it holds nothing (an empty list isn't stored for the fields a task may do without).
    pub fn drop_empty_list(&mut self, field: ListField) {
        let (slot, layout) = self.list_field(field);
        if slot.as_ref().is_some_and(Vec::is_empty) {
            Self::take(slot, layout, field.name());
        }
    }
}

#[cfg(test)]
mod tests;
