use atm_common::{ClockedRecord, Collection, Error, ProjectRecord, Result, Task, TaskId};

use crate::working::ChangeData;

mod settings;

pub use settings::{EntryChange, SettingsChanges};

/// What a change does to a project's items, as the rule that made it says (ADR-021), in the order the store writes it.
/// Each update carries the value it replaces: the store writes it only while the item still holds that value, and
/// the update reverses from it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChangeSet {
    updates: Vec<TaskUpdate>,
    archived: Vec<TaskUpdate>,
    removals: Vec<TaskRemoval>,
    creations: Vec<Task>,
    archived_creations: Vec<Task>,
    settings: SettingsChanges,
}

/// Where a task is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskPlace {
    Working,
    Archive,
}

impl TaskPlace {
    /// The place a task moves to from this one.
    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::Working => Self::Archive,
            Self::Archive => Self::Working,
        }
    }

    /// Its name, as a query on a task's place says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Archive => "archive",
        }
    }
}

/// A task taken out of its place: its value there, which the store checks it still holds, and what it becomes in the
/// other place when it moves there; none when it is deleted.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskRemoval {
    pub before: Task,
    pub from: TaskPlace,
    pub into_other: Option<Task>,
}

fn put(updates: &mut Vec<TaskUpdate>, before: Task, after: Task) {
    if let Some(earlier) = updates
        .iter_mut()
        .find(|u| u.before.id().is_some() && u.before.id() == before.id())
    {
        earlier.after = after;
    } else if before != after {
        updates.push(TaskUpdate { before, after });
    }
    updates.retain(|u| u.before != u.after);
}

fn check(updates: &[TaskUpdate], record: &ProjectRecord) -> Result<()> {
    for update in updates {
        let held = update.id().and_then(|id| record.task(id));
        if held != Some(&update.before) {
            return Err(changed_since(update));
        }
    }
    Ok(())
}

fn holds_copy(record: &ProjectRecord, before: &Task) -> bool {
    record.tasks().iter().any(|held| held == before)
}

fn check_copies(updates: &[TaskUpdate], archive: &ProjectRecord) -> Result<()> {
    match updates.iter().find(|u| !holds_copy(archive, &u.before)) {
        Some(update) => Err(changed_since(update)),
        None => Ok(()),
    }
}

fn replace_copies(updates: &[TaskUpdate], archive: &mut ProjectRecord) {
    for update in updates {
        if let Some(task) = archive
            .tasks_mut()
            .iter_mut()
            .find(|held| **held == update.before)
        {
            *task = update.after.clone();
        }
    }
}

fn replace(updates: &[TaskUpdate], record: &mut ProjectRecord) {
    for update in updates {
        if let Some(task) = record
            .tasks_mut()
            .iter_mut()
            .find(|t| t.id() == update.id())
        {
            *task = update.after.clone();
        }
    }
}

/// A task changed: its value before, which the store checks it still holds, and its value after.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskUpdate {
    pub before: Task,
    pub after: Task,
}

impl TaskUpdate {
    /// The task it changes.
    #[must_use]
    pub fn id(&self) -> Option<&TaskId> {
        self.before.id()
    }
}

impl ChangeSet {
    /// `before` becomes `after`; nothing when they are the same. A later update of the same task replaces the
    /// earlier one's after, keeping its before. A store that keeps versions checks the write against the version
    /// `after` arrived with from its read, when it has one.
    pub fn update(&mut self, before: Task, after: Task) {
        put(&mut self.updates, before, after);
    }

    /// The archived task `before` becomes `after`, as [`Self::update`] does for a working task. A store that keeps no
    /// archive refuses a change set holding one.
    pub fn update_archived(&mut self, before: Task, after: Task) {
        put(&mut self.archived, before, after);
    }

    /// `task` is made.
    pub fn create(&mut self, task: Task) {
        self.creations.push(task);
    }

    /// `task` is made in the archive. A store that keeps no archive refuses a change set holding one.
    pub fn create_archived(&mut self, task: Task) {
        self.archived_creations.push(task);
    }

    /// The settings of `before` become those of `after` (their tasks left aside), record by record: the project's own,
    /// and each sprint and release; nothing when they are the same. A later change of one keeps its first before.
    pub fn change_settings(&mut self, before: &ProjectRecord, after: &ProjectRecord) {
        self.settings.then(SettingsChanges::of(before, after));
    }

    /// The updates, in order.
    #[must_use]
    pub fn updates(&self) -> &[TaskUpdate] {
        &self.updates
    }

    /// `before` leaves `from`: into the other place as `into_other`, or deleted without one. A store that keeps no
    /// archive refuses a change set taking a task into or out of one.
    pub fn remove(&mut self, from: TaskPlace, before: Task, into_other: Option<Task>) {
        self.removals.push(TaskRemoval {
            before,
            from,
            into_other,
        });
    }

    /// The tasks taken out of their place, in order.
    #[must_use]
    pub fn removals(&self) -> &[TaskRemoval] {
        &self.removals
    }

    /// Whether it takes a task into or out of the archive, or changes one there.
    #[must_use]
    pub fn touches_archive(&self) -> bool {
        !self.archived.is_empty()
            || !self.archived_creations.is_empty()
            || self
                .removals
                .iter()
                .any(|r| r.from == TaskPlace::Archive || r.into_other.is_some())
    }

    /// The tasks it makes, in order.
    #[must_use]
    pub fn creations(&self) -> &[Task] {
        &self.creations
    }

    /// The settings it changes, if it does.
    #[must_use]
    pub fn settings(&self) -> Option<&SettingsChanges> {
        (!self.settings.is_empty()).then_some(&self.settings)
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.updates.is_empty()
            && self.archived.is_empty()
            && self.removals.is_empty()
            && self.creations.is_empty()
            && self.archived_creations.is_empty()
            && self.settings.is_empty()
    }

    /// Apply it to `data`, which holds every collection in full: the updates in place, the archived tasks' in its
    /// archive, each collection's new tasks and settings in its part.
    ///
    /// # Errors
    /// As [`Self::apply_to`], an archived task too; a part that can't be put back, an archive that can't be read.
    pub fn apply_to_data(&self, data: &mut ChangeData) -> Result<()> {
        if let Some(update) = self
            .updates
            .iter()
            .chain(&self.archived)
            .find(|u| u.before.collection() != u.after.collection())
        {
            return Err(crate::working::moved(update.before.collection()));
        }
        check(&self.updates, &data.record)?;
        let archived_before = if self.touches_archive() {
            let archive = data.archive()?;
            check_copies(&self.archived, archive)?;
            if let Some(id) = self
                .archived_creations
                .iter()
                .filter_map(Task::id)
                .find(|id| archive.task(id).is_some())
            {
                return Err(Error::Conflict(format!(
                    "{id} was archived while this command ran: run it again"
                )));
            }
            Some(archive.tasks().len())
        } else {
            None
        };
        for removal in &self.removals {
            let held = match removal.before.id() {
                Some(_) => holds_copy(place(data, removal.from)?, &removal.before),
                None => false,
            };
            if !held {
                return Err(gone_since(removal));
            }
            if let Some(moved) = &removal.into_other
                && let Some(id) = moved.id()
                && place(data, removal.from.other())?.task(id).is_some()
            {
                return Err(gone_since(removal));
            }
        }
        replace(&self.updates, &mut data.record);
        if !self.archived.is_empty() {
            replace_copies(&self.archived, data.archive()?);
        }
        for removal in &self.removals {
            let id = removal.before.id();
            place(data, removal.from)?
                .tasks_mut()
                .retain(|t| t.id() != id);
            if let Some(moved) = &removal.into_other {
                place(data, removal.from.other())?
                    .tasks_mut()
                    .push(moved.clone());
                if removal.from == TaskPlace::Working {
                    data.moving_into_archive();
                }
            }
        }
        if !self.archived_creations.is_empty() {
            let archive = data.archive()?;
            archive
                .tasks_mut()
                .extend(self.archived_creations.iter().cloned());
            archive.set_archived_at(atm_common::Instant::now());
            data.moving_into_archive();
        }
        for collection in Collection::ALL {
            let of = self.made_in(collection);
            if of.is_empty() {
                continue;
            }
            let mut part = data.part(collection);
            of.apply_to(&mut part.record)?;
            keep_counter(&mut part.record, &of.creations)?;
            data.absorb(part, collection)?;
        }
        self.keep_archive_counters(data, archived_before)
    }

    fn keep_archive_counters(
        &self,
        data: &mut ChangeData,
        archived_before: Option<usize>,
    ) -> Result<()> {
        for collection in Collection::ALL {
            let of = |tasks: &mut dyn Iterator<Item = &Task>| -> Vec<Task> {
                tasks
                    .filter(|t| t.collection() == collection)
                    .cloned()
                    .collect()
            };
            let archived = of(&mut self.archived_creations.iter());
            let removed = of(&mut self
                .removals
                .iter()
                .filter(|r| r.from == TaskPlace::Working)
                .map(|r| &r.before)
                .chain(
                    self.updates
                        .iter()
                        .filter(|u| u.after.is_deleted() && !u.before.is_deleted())
                        .map(|u| &u.before),
                ));
            if archived.is_empty() && removed.is_empty() {
                continue;
            }
            let mut part = data.part(collection);
            keep_counter_past(&mut part.record, &archived, &removed)?;
            data.absorb(part, collection)?;
        }
        if let Some(before) = archived_before {
            let after = data.archive()?.tasks().len();
            if after != before {
                data.record.set_archived_count(after as u64);
            }
        }
        Ok(())
    }

    fn made_in(&self, collection: Collection) -> Self {
        Self {
            updates: Vec::new(),
            archived: Vec::new(),
            removals: Vec::new(),
            creations: self
                .creations
                .iter()
                .filter(|t| t.collection() == collection)
                .cloned()
                .collect(),
            archived_creations: Vec::new(),
            settings: if collection == Collection::Tasks {
                self.settings.clone()
            } else {
                SettingsChanges::default()
            },
        }
    }

    /// Apply it to `record`, which holds the working tasks in full: each update's task replaced by its after, the new
    /// tasks added after the others, the settings replaced. The archived tasks' updates are [`Self::apply_to_data`]'s.
    ///
    /// # Errors
    /// `Conflict` when a task isn't there or holds another value than the update's before, a new task's ID is taken,
    /// or the settings changed (another change came between the read and the write): nothing is applied then.
    pub fn apply_to(&self, record: &mut ProjectRecord) -> Result<()> {
        check(&self.updates, record)?;
        for task in &self.creations {
            if let Some(id) = task.id().filter(|id| record.task(id).is_some()) {
                return Err(Error::Conflict(format!(
                    "{id} was made while this command ran: run it again"
                )));
            }
        }
        self.settings.apply_to(record)?;
        record.tasks_mut().extend(self.creations.iter().cloned());
        replace(&self.updates, record);
        Ok(())
    }
}

fn legacy_number(id: &TaskId) -> Option<i64> {
    let text = id.as_str();
    let digits = text.len() - text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    text[text.len() - digits..].parse().ok()
}

fn keep_counter(record: &mut ProjectRecord, made: &[Task]) -> Result<()> {
    if made.is_empty() {
        return Ok(());
    }
    if record.keys_format() {
        let next = atm_common::keys::next_task_number(record, &[])?;
        if record.next_number() != Some(next) {
            record.set_next_number(next);
        }
        return Ok(());
    }
    let highest = made
        .iter()
        .filter_map(Task::id)
        .filter_map(legacy_number)
        .max();
    if let Some(after) = highest.and_then(|n| n.checked_add(1))
        && record.next_id().is_some_and(|kept| kept < after)
    {
        record.set_next_id(after);
    }
    Ok(())
}

fn keep_counter_past(
    record: &mut ProjectRecord,
    archived: &[Task],
    removed: &[Task],
) -> Result<()> {
    if record.keys_format() {
        let gone: Vec<Task> = archived.iter().chain(removed).cloned().collect();
        let next = atm_common::keys::next_task_number(record, &gone)?;
        if record.next_number() != Some(next) {
            record.set_next_number(next);
        }
        return Ok(());
    }
    if archived.is_empty() {
        return Ok(());
    }
    let highest = record
        .tasks()
        .iter()
        .chain(archived)
        .filter_map(Task::id)
        .filter_map(legacy_number)
        .max();
    if let Some(after) = highest.and_then(|n| n.checked_add(1))
        && record.next_id().is_none_or(|kept| kept < after)
    {
        record.set_next_id(after);
    }
    Ok(())
}

fn place(data: &mut ChangeData, place: TaskPlace) -> Result<&mut ProjectRecord> {
    match place {
        TaskPlace::Working => Ok(&mut data.record),
        TaskPlace::Archive => data.archive(),
    }
}

/// The refusal of a removal whose task changed or moved since it was read.
#[must_use]
pub fn gone_since(removal: &TaskRemoval) -> Error {
    changed_task(&removal.before)
}

fn changed_task(task: &Task) -> Error {
    let id = task.id().map_or_else(String::new, ToString::to_string);
    Error::Conflict(format!(
        "{id} changed while this command ran: run it again to work on it as it is now"
    ))
}

/// The refusal of a settings update whose settings changed since they were read.
#[must_use]
pub fn settings_changed() -> Error {
    Error::Conflict("the project's settings changed while this command ran: run it again".into())
}

/// The refusal of an update whose task changed since it was read.
#[must_use]
pub fn changed_since(update: &TaskUpdate) -> Error {
    changed_task(&update.before)
}

#[cfg(test)]
mod tests;
