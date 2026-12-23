//! What a person or an agent writes on a task: a new task drafted from what they gave, and the fields `atm task edit`
//! changes, each by its own method taking the field's own type, and its sprint and release. Whether a value is allowed
//! (a type of the project's, a task that exists) is the editing rules' to check (atm-lib's `edit`); these write it.
//!
//! The list fields each have their own methods rather than one set over a list named at run time (CR-299): their
//! entries are of different types (a label, a path in the project, a component, a task, a dependency, a text), so one
//! set would take text and parse it again. The work they share is the private helpers below, over any entry type.

use super::writing::named;
use super::{Collaborator, HistoryEntry, ReviewMode, Task};
use crate::ids::{
    ComponentId, Label, PriorityId, ProjectPath, ReleaseId, SprintId, StatusId, TaskAlias, TaskId,
    TaskKey, TaskReference, TypeId,
};
use crate::{Actor, Instant};

/// `slot` becomes `value` unless it holds it. Whether that changed it.
fn put_changed<T: PartialEq>(slot: &mut Option<T>, value: T) -> bool {
    if slot.as_ref() == Some(&value) {
        return false;
    }
    *slot = Some(value);
    true
}

/// `slot`, when it holds `from`, becomes `to`. Whether it did.
fn rename_value<T: PartialEq + Clone>(slot: &mut Option<T>, (from, to): (&T, &T)) -> bool {
    if slot.as_ref() != Some(from) {
        return false;
    }
    *slot = Some(to.clone());
    true
}

/// A list field's change for `atm task edit`: the entries in `remove` go, then those in `add` it didn't hold come
/// last, in their order. A field that isn't a list is read as an empty one. Whether that changed it; a list left as it
/// was isn't written.
fn edit_entries<T: PartialEq + Clone>(
    slot: &mut Option<Vec<T>>,
    (add, remove): (&[T], &[T]),
) -> bool {
    let current = slot.as_deref().unwrap_or_default();
    let mut updated: Vec<T> = current
        .iter()
        .filter(|entry| !remove.contains(entry))
        .cloned()
        .collect();
    updated.extend(add.iter().filter(|a| !current.contains(a)).cloned());
    if updated == current {
        return false;
    }
    *slot = Some(updated);
    true
}

/// The list field's entry `from` becomes `to`, where it is; a task that held both keeps the first of the two. Whether
/// it held `from`.
fn rename_entry<T: PartialEq + Clone>(slot: &mut Option<Vec<T>>, (from, to): (&T, &T)) -> bool {
    let Some(entries) = slot.as_mut().filter(|e| e.contains(from)) else {
        return false;
    };
    for entry in entries.iter_mut().filter(|e| *e == from) {
        *entry = to.clone();
    }
    let mut kept = false;
    entries.retain(|entry| entry != to || !std::mem::replace(&mut kept, true));
    true
}

/// The list field goes when it holds nothing (an empty list isn't stored for the fields a task may do without).
fn drop_empty<T>(slot: &mut Option<Vec<T>>) {
    if slot.as_ref().is_some_and(Vec::is_empty) {
        *slot = None;
    }
}

impl Task {
    /// A new task called `name`, its ID still to come ([`Task::set_id`]).
    #[must_use]
    pub fn draft(name: &str) -> Self {
        let mut task = Self::new();
        task.name = Some(name.to_string());
        task
    }

    /// Its ID becomes `id`.
    pub fn set_id(&mut self, id: &TaskId) {
        self.id = Some(id.clone());
    }

    /// Its number in its project becomes `number`.
    pub fn set_number(&mut self, number: u64) {
        self.number = Some(number);
    }

    /// `alias` is one of its aliases, once: a key it was known by, which a reference to it still finds.
    pub fn add_alias(&mut self, alias: TaskAlias) {
        let aliases = self.aliases.get_or_insert_with(Vec::new);
        if !aliases.contains(&alias) {
            aliases.push(alias);
        }
    }

    /// Its key is `key` where it is served, right after its ID: worked out, never stored ([`crate::keys::with_key`]).
    /// A key it carried is replaced; a task without an ID carries none.
    pub(crate) fn set_key(&mut self, key: TaskKey) {
        self.key = self.id.is_some().then_some(key);
    }

    /// Created at `at`, by `by` when someone is named: its first change too.
    pub fn mark_created(&mut self, at: Instant, by: Option<&Actor>) {
        self.created_at = Some(at);
        self.updated_at = Some(at);
        if let Some(by) = named(by) {
            self.created_by = Some(by.clone());
            self.updated_by = Some(by);
        }
    }

    /// Its name becomes `name`. Whether that changed it.
    pub fn set_name(&mut self, name: &str) -> bool {
        put_changed(&mut self.name, name.to_string())
    }

    /// Its description becomes `description`. Whether that changed it.
    pub fn set_description(&mut self, description: &str) -> bool {
        put_changed(&mut self.description, description.to_string())
    }

    /// Its type becomes `type_id`. Whether that changed it.
    pub fn set_type(&mut self, type_id: &TypeId) -> bool {
        put_changed(&mut self.type_id, type_id.clone())
    }

    /// Its type, when it is `from`, becomes `to` (a type the project renamed). Whether it did.
    pub fn rename_type(&mut self, from: &TypeId, to: &TypeId) -> bool {
        rename_value(&mut self.type_id, (from, to))
    }

    /// Its own priority becomes `priority`. Whether that changed it.
    pub fn set_priority(&mut self, priority: &PriorityId) -> bool {
        put_changed(&mut self.priority, priority.clone())
    }

    /// Its own priority, when it is `from`, becomes `to` (a priority the project renamed). Whether it did.
    pub fn rename_priority(&mut self, from: &PriorityId, to: &PriorityId) -> bool {
        rename_value(&mut self.priority, (from, to))
    }

    /// Its own review mode becomes `mode`. Whether that changed it.
    pub fn set_review_mode(&mut self, mode: ReviewMode) -> bool {
        put_changed(&mut self.review_mode, mode)
    }

    /// Its own review mode goes (its component's or the project's applies). Whether it had one.
    pub fn unset_review_mode(&mut self) -> bool {
        self.review_mode.take().is_some()
    }

    /// Its work is done together with `with`. Whether that changed it.
    pub fn set_with(&mut self, with: Collaborator) -> bool {
        put_changed(&mut self.with, with)
    }

    /// Its work is done together with no one. Whether it was with someone.
    pub fn unset_with(&mut self) -> bool {
        self.with.take().is_some()
    }

    /// Its own release becomes `release`. Whether that changed it.
    pub fn set_release(&mut self, release: &ReleaseId) -> bool {
        put_changed(&mut self.release, release.clone())
    }

    /// Its own release goes (its sprint's applies). Whether it had one.
    pub fn unset_release(&mut self) -> bool {
        self.release.take().is_some()
    }

    /// Its own release, when it is `from`, becomes `to` (a release the project renamed). Whether it did.
    pub fn rename_release(&mut self, from: &ReleaseId, to: &ReleaseId) -> bool {
        rename_value(&mut self.release, (from, to))
    }

    /// Its status, when it is `from`, becomes `to` (a status the project renamed). Whether it did.
    pub fn rename_status(&mut self, from: &StatusId, to: &StatusId) -> bool {
        rename_value(&mut self.status, (from, to))
    }

    /// Its files become `files`.
    pub fn set_files(&mut self, files: Vec<ProjectPath>) {
        self.files = Some(files);
    }

    /// Its labels become `labels`.
    pub fn set_labels(&mut self, labels: Vec<Label>) {
        self.labels = Some(labels);
    }

    /// Its requirements become `requirements`.
    pub fn set_requirements(&mut self, requirements: Vec<String>) {
        self.requirements = Some(requirements);
    }

    /// Its use cases become `use_cases`.
    pub fn set_use_cases(&mut self, use_cases: Vec<String>) {
        self.use_cases = Some(use_cases);
    }

    /// Its components become `components`.
    pub fn set_components(&mut self, components: Vec<ComponentId>) {
        self.components = Some(components);
    }

    /// The tasks it is related to become `related`.
    pub fn set_related(&mut self, related: Vec<TaskReference>) {
        self.related = Some(related);
    }

    /// The tasks it waits for become `dependencies`.
    pub fn set_dependencies(&mut self, dependencies: Vec<TaskReference>) {
        self.dependencies = Some(dependencies);
    }

    /// `atm task edit`'s change to its files (see [`Task::edit_labels`]).
    pub fn edit_files(&mut self, add: &[ProjectPath], remove: &[ProjectPath]) -> bool {
        edit_entries(&mut self.files, (add, remove))
    }

    /// `atm task edit`'s change to its labels: the entries in `remove` go, then those in `add` it didn't hold come
    /// last, in their order. A field that isn't a list is read as an empty one. Whether that changed it; a list left
    /// as it was isn't written.
    pub fn edit_labels(&mut self, add: &[Label], remove: &[Label]) -> bool {
        edit_entries(&mut self.labels, (add, remove))
    }

    /// `atm task edit`'s change to its requirements (see [`Task::edit_labels`]).
    pub fn edit_requirements(&mut self, add: &[String], remove: &[String]) -> bool {
        edit_entries(&mut self.requirements, (add, remove))
    }

    /// `atm task edit`'s change to its use cases (see [`Task::edit_labels`]).
    pub fn edit_use_cases(&mut self, add: &[String], remove: &[String]) -> bool {
        edit_entries(&mut self.use_cases, (add, remove))
    }

    /// `atm task edit`'s change to its components (see [`Task::edit_labels`]).
    pub fn edit_components(&mut self, add: &[ComponentId], remove: &[ComponentId]) -> bool {
        edit_entries(&mut self.components, (add, remove))
    }

    /// `atm task edit`'s change to the tasks it is related to (see [`Task::edit_labels`]).
    pub fn edit_related(&mut self, add: &[TaskReference], remove: &[TaskReference]) -> bool {
        edit_entries(&mut self.related, (add, remove))
    }

    /// `atm task edit`'s change to the tasks it waits for (see [`Task::edit_labels`]).
    pub fn edit_dependencies(&mut self, add: &[TaskReference], remove: &[TaskReference]) -> bool {
        edit_entries(&mut self.dependencies, (add, remove))
    }

    /// `component` is added at the end of its components, unless it has it: a field that isn't a list becomes one with
    /// `component` alone. Whether it was added.
    pub fn add_component(&mut self, component: &ComponentId) -> bool {
        edit_entries(&mut self.components, (std::slice::from_ref(component), &[]))
    }

    /// The label `label` goes, wherever it is; the field goes when that empties it. Whether it had it.
    pub fn remove_label(&mut self, label: &Label) -> bool {
        let Some(labels) = self.labels.as_mut() else {
            return false;
        };
        let before = labels.len();
        labels.retain(|l| l != label);
        let removed = labels.len() < before;
        drop_empty(&mut self.labels);
        removed
    }

    /// Its label `from` becomes `to`, where it is (a label the project renamed); a task that had both keeps the first
    /// of the two. Whether it had `from`.
    pub fn rename_label(&mut self, from: &Label, to: &Label) -> bool {
        rename_entry(&mut self.labels, (from, to))
    }

    /// Its component `from` becomes `to`, where it is (a component the project renamed); a task in both keeps the first
    /// of the two. Whether it was in `from`.
    pub fn rename_component(&mut self, from: &ComponentId, to: &ComponentId) -> bool {
        rename_entry(&mut self.components, (from, to))
    }

    /// The sprint `from` (its name in any case) is called `to` now: on the task, and in its history. Whether it named
    /// it.
    pub fn rename_sprint(&mut self, from: &SprintId, to: &SprintId) -> bool {
        let mut changed = false;
        if self
            .sprint
            .as_ref()
            .is_some_and(|s| s.is_named(from.as_str()))
        {
            self.sprint = Some(to.clone());
            changed = true;
        }
        for entry in self.sprint_history.iter_mut().flatten() {
            if entry.sprint().is_some_and(|s| s.is_named(from.as_str())) {
                entry.rename_sprint(to.clone());
                changed = true;
            }
        }
        changed
    }

    /// In `sprint`, or in the backlog (`None`), from `at`. Every change ends the open `sprint_history` entry and, for
    /// a sprint, starts a new one (SR-2.5). Whether anything changed.
    pub fn set_sprint(&mut self, sprint: Option<&SprintId>, at: Instant) -> bool {
        if self.sprint.as_ref() == sprint {
            return false;
        }
        let history = self.sprint_history.get_or_insert_with(Vec::new);
        for entry in history.iter_mut().filter(|entry| entry.is_open()) {
            entry.end(at);
        }
        self.sprint = sprint.cloned();
        if let Some(sprint) = sprint {
            history.push(HistoryEntry::stay(sprint.clone(), at));
        }
        drop_empty(&mut self.sprint_history);
        true
    }

    /// Its components go when it is in none (an empty list isn't stored for them).
    pub fn drop_empty_components(&mut self) {
        drop_empty(&mut self.components);
    }

    /// The tasks it is related to go when it is related to none (an empty list isn't stored for them).
    pub fn drop_empty_related(&mut self) {
        drop_empty(&mut self.related);
    }
}

#[cfg(test)]
mod tests;
