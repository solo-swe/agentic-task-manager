//! How a project's tasks are named (ADR-007 §5, §7): a reference resolved to the stored ID, a dependency possibly
//! another project's, and the key a task is shown and handed on by.

use atm_common::{ForeignReference, Result};

use super::Project;

impl Project {
    /// The stored ID of the task a reference names (ADR-007 §5): in a keys-format file, a key, a key with an earlier
    /// prefix, an alias or a UUID becomes the task's UUID (archived tasks too); in a file from before task keys the
    /// reference is the ID, given back as it is (the command then says what it says of an unknown one).
    ///
    /// # Errors
    /// In a keys-format file, a reference that names no task (saying why), or several; task data that can't be read.
    pub fn resolve_task(&self, reference: &str) -> Result<String> {
        // `~ATM-538`, as atm printed a provisional key before ADR-009, is the key (ATM-594)
        let reference = atm_common::keys::without_draft_mark(reference);
        let record = self.store.record()?;
        if !atm_common::keys::keys_format(record) {
            return Ok(reference.to_string());
        }
        // Read where it is, never copied (ATM-708)
        let archive = self.store.list_archived()?;
        let found = atm_common::keys::resolve(record, &archive, reference)?;
        Ok(found.task.id().unwrap_or(reference).to_string())
    }

    /// [`Project::resolve_task`], checked: the task is among the working tasks, as a command that changes it needs
    /// (ATM-682, audit C17: so `--dry-run` refuses what the real run would). Its stored ID.
    ///
    /// # Errors
    /// As [`Project::resolve_task`]; no such working task (saying when it is archived).
    pub fn working_task(&self, reference: &str) -> Result<String> {
        let id = self.resolve_task(reference)?;
        if self.store.get_task(&id)?.is_some() {
            return Ok(id);
        }
        let archived = self
            .store
            .list_archived()?
            .iter()
            .any(|t| t.id() == Some(id.as_str()));
        Err(crate::lookup::no_task(reference, archived))
    }

    /// A dependency or related task to store (ADR-007 §5, §7): a task of this project by [`Project::resolve_task`], or,
    /// when the key's prefix is another registered project's, that task as `<project id>:<UUID>`.
    ///
    /// # Errors
    /// No task of either; several projects with that key.
    pub fn resolve_dependency(&self, reference: &str) -> Result<String> {
        let reference = reference.trim();
        // Already another project's task (`<project id>:<UUID>`): kept when that task can be found (ADR-007 §8, the
        // way to name one whose key two projects share)
        if let Some(other) = ForeignReference::parse(reference) {
            return match crate::foreign::status(&crate::AtmRuntime::of_project(self), &other) {
                Some(_) => Ok(other.to_string()),
                None => Err(atm_common::Error::NotFound(format!(
                    "no task {reference} among your registered projects"
                ))),
            };
        }
        match self.resolve_task(reference) {
            Ok(id) => Ok(id),
            Err(e) => {
                if !atm_common::keys::keys_format(self.store.record()?) {
                    return Err(e);
                }
                if atm_common::ids::valid_task_uuid(reference) {
                    // Another registered project's task by its UUID alone
                    return crate::foreign::find_uuid(self, reference)
                        .map(|other| other.to_string())
                        .ok_or(e);
                }
                match crate::foreign::resolve_in_other_project(self, reference)? {
                    Some(other) => Ok(other.to_string()),
                    None => Err(e),
                }
            }
        }
    }

    /// [`Project::resolve_dependency`] for several.
    ///
    /// # Errors
    /// As [`Project::resolve_dependency`].
    pub fn resolve_dependencies(&self, references: &[String]) -> Result<Vec<String>> {
        references
            .iter()
            .map(|r| self.resolve_dependency(r))
            .collect()
    }

    /// [`Project::resolve_task`] for several.
    ///
    /// # Errors
    /// As [`Project::resolve_task`].
    pub fn resolve_tasks(&self, references: &[String]) -> Result<Vec<String>> {
        references.iter().map(|r| self.resolve_task(r)).collect()
    }

    /// How a task is named where atm keeps or hands on a reference to it (a review's tasks, `--json`, ATM-594): its key;
    /// its ID before task keys.
    #[must_use]
    pub fn task_key(&self, task: &atm_common::Task) -> String {
        let id = || task.id().unwrap_or_default().to_string();
        self.store
            .record()
            .ok()
            .and_then(|record| atm_common::keys::key_of(record, task))
            .unwrap_or_else(id)
    }

    /// How a task is shown to people: its key, plain from creation (ADR-009), in a keys-format file; its ID before task
    /// keys. The same as [`Project::task_key`] now that no key is provisional.
    #[must_use]
    pub fn task_label(&self, task: &atm_common::Task) -> String {
        self.task_key(task)
    }
}

#[cfg(test)]
mod tests;
