use atm_common::{ForeignReference, Result, TaskId, TaskReference};

use super::Project;

impl Project {
    /// The stored ID of the task a reference names (ADR-007 §5): in a keys-format file, a key, a key with an earlier
    /// prefix, an alias or a UUID becomes the task's UUID (archived tasks too); in a file from before task keys the
    /// reference is the ID, given back as it is (the command then says what it says of an unknown one).
    ///
    /// # Errors
    /// In a keys-format file, a reference that names no task (saying why), or several; before task keys, a reference
    /// no task's ID can be (`no task …`); task data that can't be read.
    pub fn resolve_task(&self, reference: &str) -> Result<TaskId> {
        let reference = atm_common::keys::without_draft_mark(reference);
        if let Some(id) = self.resolved_by_index(reference) {
            return id;
        }
        let data = self.data();
        let settings = data.settings()?;
        if !atm_common::keys::keys_format(&settings) {
            return TaskId::parse(reference).map_err(|_| crate::lookup::no_task(reference, false));
        }
        let record = settings.with_tasks(data.tasks(&atm_db::Query::new())?);
        let archive = data.archived_tasks()?;
        let found = atm_common::keys::resolve(&record, &archive, reference)?;
        found
            .task
            .id()
            .cloned()
            .ok_or_else(|| crate::lookup::no_task(reference, false))
    }

    fn resolved_by_index(&self, reference: &str) -> Option<Result<TaskId>> {
        use atm_common::ids::valid_task_uuid;
        use atm_common::keys::{MatchKind, key_number, keys_format, resolve};
        let data = self.data();
        let settings = data.settings().ok()?;
        if !keys_format(&settings) {
            return Some(
                TaskId::parse(reference).map_err(|_| crate::lookup::no_task(reference, false)),
            );
        }
        let candidates = if valid_task_uuid(reference) {
            data.tasks_with_ids(&[TaskId::parse(reference).ok()?])
                .ok()?
        } else {
            data.tasks_numbered(key_number(reference)?).ok()?
        };
        let held = settings.with_tasks(candidates);
        let found = resolve(&held, &[] as &[atm_common::Task], reference).ok()?;
        matches!(
            found.via,
            MatchKind::Uuid | MatchKind::Key | MatchKind::EarlierPrefix
        )
        .then(|| found.task.id().cloned())
        .flatten()
        .map(Ok)
    }

    /// [`Project::resolve_task`], checked: the task is among the working tasks, as a command that changes it needs
    /// (ATM-682, audit C17: so `--dry-run` refuses what the real run would). Its stored ID.
    ///
    /// # Errors
    /// As [`Project::resolve_task`]; no such working task (saying when it is archived).
    pub fn working_task(&self, reference: &str) -> Result<TaskId> {
        let id = self.resolve_task(reference)?;
        if self.read_task(&id)?.is_some() {
            return Ok(id);
        }
        let archived = self.data().archived_task(&id)?.is_some();
        Err(crate::lookup::no_task(reference, archived))
    }

    /// A dependency or related task to store (ADR-007 §5, §7): a task of this project by [`Project::resolve_task`], or,
    /// when the key's prefix is another registered project's, that task as `<project id>:<UUID>`.
    ///
    /// # Errors
    /// No task of either; several projects with that key.
    pub fn resolve_dependency(&self, reference: &str) -> Result<TaskReference> {
        let reference = reference.trim();
        if let Some(other) = ForeignReference::parse(reference) {
            return match crate::foreign::status(self.runtime(), &other) {
                Some(_) => Ok(TaskReference::Foreign(other)),
                None => Err(atm_common::Error::NotFound(format!(
                    "no task {reference} among your registered projects"
                ))),
            };
        }
        match self.resolve_task(reference) {
            Ok(id) => Ok(TaskReference::Task(id)),
            Err(e) => {
                if !atm_common::keys::keys_format(&self.settings()?) {
                    return Err(e);
                }
                if let Ok(uuid) = TaskId::parse(reference)
                    && uuid.is_uuid()
                {
                    return crate::foreign::find_uuid(self, &uuid)
                        .map(TaskReference::Foreign)
                        .ok_or(e);
                }
                match crate::foreign::resolve_in_other_project(self, reference)? {
                    Some(other) => Ok(TaskReference::Foreign(other)),
                    None => Err(e),
                }
            }
        }
    }

    /// [`Project::resolve_dependency`] for several.
    ///
    /// # Errors
    /// As [`Project::resolve_dependency`].
    pub fn resolve_dependencies(&self, references: &[String]) -> Result<Vec<TaskReference>> {
        references
            .iter()
            .map(|r| self.resolve_dependency(r))
            .collect()
    }

    /// [`Project::resolve_task`] for several.
    ///
    /// # Errors
    /// As [`Project::resolve_task`].
    pub fn resolve_tasks(&self, references: &[String]) -> Result<Vec<TaskId>> {
        references.iter().map(|r| self.resolve_task(r)).collect()
    }

    /// Its settings: the record without its tasks, what the keys and vocabularies are read from.
    ///
    /// # Errors
    /// The task data can't be read.
    pub fn settings(&self) -> Result<atm_common::ProjectRecord> {
        self.data().settings()
    }

    /// The working task `id`.
    ///
    /// # Errors
    /// The task data can't be read.
    pub fn read_task(&self, id: &TaskId) -> Result<Option<atm_common::Task>> {
        self.data().task(id)
    }

    /// How a task is named where atm keeps or hands on a reference to it (a review's tasks, `--json`, ATM-594): its key;
    /// its ID before task keys. A name to show, whichever of the two it is.
    #[must_use]
    pub fn task_key(&self, task: &atm_common::Task) -> String {
        task_key_in(self.settings().ok().as_ref(), task)
    }

    /// How a task is shown to people: its key, plain from creation (ADR-009), in a keys-format file; its ID before task
    /// keys. The same as [`Project::task_key`] now that no key is provisional.
    #[must_use]
    pub fn task_label(&self, task: &atm_common::Task) -> String {
        self.task_key(task)
    }

    /// `text` with each task UUID in it shown as the project's label for that task ([`Self::task_label`]), as people
    /// read the lines atm prints (ATM-557, ATM-991): archived tasks too, read where they are. A UUID naming no task of
    /// the project, and every UUID when the task data can't be read, stays as it is.
    #[must_use]
    pub fn labeled(&self, text: &str) -> String {
        use atm_common::ids::{TASK_UUID_LENGTH, first_task_uuid};
        if first_task_uuid(text).is_none() {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = first_task_uuid(rest) {
            out.push_str(&rest[..at]);
            let uuid = &rest[at..at + TASK_UUID_LENGTH];
            match self.task_of_uuid(uuid) {
                Some(task) => out.push_str(&self.task_label(&task)),
                None => out.push_str(uuid),
            }
            rest = &rest[at + TASK_UUID_LENGTH..];
        }
        out.push_str(rest);
        out
    }

    fn task_of_uuid(&self, uuid: &str) -> Option<atm_common::Task> {
        let id = TaskId::parse(uuid).ok()?;
        if let Ok(Some(task)) = self.read_task(&id) {
            return Some(task);
        }
        self.data().archived_task(&id).ok().flatten()
    }
}

/// [`Project::task_key`] with the project's `settings` read once, for naming many tasks.
#[must_use]
pub fn task_key_in(
    settings: Option<&atm_common::ProjectRecord>,
    task: &atm_common::Task,
) -> String {
    settings
        .and_then(|settings| atm_common::keys::key_of(settings, task))
        .map_or_else(
            || task.id().map(ToString::to_string).unwrap_or_default(),
            |key| key.to_string(),
        )
}

#[cfg(test)]
mod tests;
