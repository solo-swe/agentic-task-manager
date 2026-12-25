use atm_common::{Error, ProjectRecord, Result, Task, TaskId};

/// What a change does to a project's items, as the rule that made it says (ADR-021), in the order the store writes it.
/// Each update carries the value it replaces: the store writes it only while the item still holds that value, and
/// the update reverses from it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChangeSet {
    updates: Vec<TaskUpdate>,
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
        if let Some(earlier) = self
            .updates
            .iter_mut()
            .find(|u| u.before.id().is_some() && u.before.id() == before.id())
        {
            earlier.after = after;
        } else if before != after {
            self.updates.push(TaskUpdate { before, after });
        }
        self.updates.retain(|u| u.before != u.after);
    }

    /// The updates, in order.
    #[must_use]
    pub fn updates(&self) -> &[TaskUpdate] {
        &self.updates
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.updates.is_empty()
    }

    /// Apply it to `record`, which holds the tasks in full: each update's task replaced by its after.
    ///
    /// # Errors
    /// `Conflict` when a task isn't there or holds another value than the update's before (another change came
    /// between the read and the write): nothing is applied then.
    pub fn apply_to(&self, record: &mut ProjectRecord) -> Result<()> {
        for update in &self.updates {
            let held = update.id().and_then(|id| record.task(id));
            if held != Some(&update.before) {
                return Err(changed_since(update));
            }
        }
        for update in &self.updates {
            if let Some(task) = record
                .tasks_mut()
                .iter_mut()
                .find(|t| t.id() == update.id())
            {
                *task = update.after.clone();
            }
        }
        Ok(())
    }
}

/// The refusal of an update whose task changed since it was read.
#[must_use]
pub fn changed_since(update: &TaskUpdate) -> Error {
    let id = update.id().map_or_else(String::new, ToString::to_string);
    Error::Conflict(format!(
        "{id} changed while this command ran: run it again to work on it as it is now"
    ))
}

#[cfg(test)]
mod tests;
