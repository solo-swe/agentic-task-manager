use atm_common::{Collection, Error, ProjectRecord, Result, Task, TaskId};

use crate::working::ChangeData;

/// What a change does to a project's items, as the rule that made it says (ADR-021), in the order the store writes it.
/// Each update carries the value it replaces: the store writes it only while the item still holds that value, and
/// the update reverses from it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChangeSet {
    updates: Vec<TaskUpdate>,
    archived: Vec<TaskUpdate>,
    removals: Vec<TaskRemoval>,
    creations: Vec<Task>,
    settings: Option<SettingsUpdate>,
    archive_settings: Option<SettingsUpdate>,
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

/// The project's settings changed (the record without its tasks: its meta and vocabularies, the next task number):
/// their value before, which the store checks they still hold, and after.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsUpdate {
    pub before: ProjectRecord,
    pub after: ProjectRecord,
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
    /// earlier one's after, keeping its before.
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

    /// The settings `before` become `after` (each a record without its tasks); nothing when they are the same.
    pub fn change_settings(&mut self, before: ProjectRecord, after: ProjectRecord) {
        let before = self
            .settings
            .take()
            .map_or(before, |earlier| earlier.before);
        if before != after {
            self.settings = Some(SettingsUpdate { before, after });
        }
    }

    /// The archive's own settings `before` become `after` (each a record without its tasks), as
    /// [`Self::change_settings`] does for the project's.
    pub fn change_archive_settings(&mut self, before: ProjectRecord, after: ProjectRecord) {
        let before = self
            .archive_settings
            .take()
            .map_or(before, |earlier| earlier.before);
        if before != after {
            self.archive_settings = Some(SettingsUpdate { before, after });
        }
    }

    /// The archive's settings it changes, if it does.
    #[must_use]
    pub fn archive_settings(&self) -> Option<&SettingsUpdate> {
        self.archive_settings.as_ref()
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
            || self.archive_settings.is_some()
            || self
                .removals
                .iter()
                .any(|r| r.from == TaskPlace::Archive || r.into_other.is_some())
    }

    /// The archived tasks' updates, in order.
    #[must_use]
    pub fn archived_updates(&self) -> &[TaskUpdate] {
        &self.archived
    }

    /// The tasks it makes, in order.
    #[must_use]
    pub fn creations(&self) -> &[Task] {
        &self.creations
    }

    /// The settings it changes, if it does.
    #[must_use]
    pub fn settings(&self) -> Option<&SettingsUpdate> {
        self.settings.as_ref()
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.updates.is_empty()
            && self.archived.is_empty()
            && self.removals.is_empty()
            && self.creations.is_empty()
            && self.settings.is_none()
            && self.archive_settings.is_none()
    }

    /// Apply it to `data`, which holds every collection in full: the updates in place, the archived tasks' in its
    /// archive, each collection's new tasks and settings in its part.
    ///
    /// # Errors
    /// As [`Self::apply_to`], an archived task too; a part that can't be put back, an archive that can't be read.
    pub fn apply_to_data(&self, data: &mut ChangeData) -> Result<()> {
        check(&self.updates, &data.record)?;
        if self.touches_archive() {
            let archive = data.archive()?;
            check(&self.archived, archive)?;
            if let Some(settings) = &self.archive_settings
                && archive.with_tasks(Vec::new()) != settings.before
            {
                return Err(settings_changed());
            }
        }
        for removal in &self.removals {
            let held = match removal.before.id() {
                Some(id) => place(data, removal.from)?.task(id).cloned(),
                None => None,
            };
            if held.as_ref() != Some(&removal.before) {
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
            replace(&self.archived, data.archive()?);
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
        if let Some(settings) = &self.archive_settings {
            let archive = data.archive()?;
            let tasks = std::mem::take(archive.tasks_mut());
            *archive = settings.after.with_tasks(tasks);
        }
        for collection in Collection::ALL {
            let of = self.made_in(collection);
            if of.is_empty() {
                continue;
            }
            let mut part = data.part(collection);
            of.apply_to(&mut part.record)?;
            data.absorb(part, collection)?;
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
            settings: self
                .settings
                .clone()
                .filter(|s| s.before.collection() == collection),
            archive_settings: None,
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
        if let Some(settings) = &self.settings
            && record.with_tasks(Vec::new()) != settings.before
        {
            return Err(settings_changed());
        }
        if let Some(settings) = &self.settings {
            let tasks = std::mem::take(record.tasks_mut());
            *record = settings.after.with_tasks(tasks);
        }
        record.tasks_mut().extend(self.creations.iter().cloned());
        replace(&self.updates, record);
        Ok(())
    }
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
