use std::fmt::Display;

use atm_common::{
    Claim, Error, Project, ProjectUid, RecordVersion, Release, ReleaseId, Result, Sprint, SprintId,
    Task, TaskId,
};
use atm_db::{Dao, TaskStore};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::TRIES;

/// A record a decision writes field by field: a task, a sprint, a release, the project.
pub trait Record: Serialize + DeserializeOwned {
    /// The fields every write sets afresh (when, and by whom), which two writes never clash on.
    const STAMPS: &'static [&'static str] = &[];

    /// The state of the record the store gave when it was read, for a write to name.
    fn version(&self) -> Option<&RecordVersion>;
}

impl Record for Task {
    const STAMPS: &'static [&'static str] = &["updated_at", "updated_by"];

    fn version(&self) -> Option<&RecordVersion> {
        Task::version(self)
    }
}

impl Record for Project {
    fn version(&self) -> Option<&RecordVersion> {
        Project::version(self)
    }
}

impl Record for Sprint {
    fn version(&self) -> Option<&RecordVersion> {
        Sprint::version(self)
    }
}

impl Record for Release {
    fn version(&self) -> Option<&RecordVersion> {
        Release::version(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct FieldChange {
    field: String,
    read: Option<Value>,
    value: Option<Value>,
}

/// The fields an update of a `T` sets, each to a value (never "add one" or "toggle"), with what each held when the
/// record was read: so it can be written again with the effect of once (docs/store-writes-design.md §4).
#[derive(Debug, Clone, PartialEq)]
pub struct FieldChanges<T> {
    changes: Vec<FieldChange>,
    record: std::marker::PhantomData<T>,
}

enum UpdateOutcome<T> {
    Held,
    Write(T),
    Clash(String),
}

fn fields_of<T: Serialize>(record: &T) -> Result<Map<String, Value>> {
    match serde_json::to_value(record) {
        Ok(Value::Object(fields)) => Ok(fields),
        Ok(_) => Err(Error::failed("a record is written as an object of fields")),
        Err(e) => Err(Error::failed(format!("a record can't be written: {e}"))),
    }
}

impl<T: Record> FieldChanges<T> {
    /// The fields `after` sets that `read`, the record as read, held otherwise.
    ///
    /// # Errors
    /// When either can't be written as fields.
    pub fn between(read: &T, after: &T) -> Result<Self> {
        let read = fields_of(read)?;
        let after = fields_of(after)?;
        let mut names: Vec<&String> = read.keys().chain(after.keys()).collect();
        names.sort();
        names.dedup();
        let changes = names
            .into_iter()
            .filter(|name| read.get(*name) != after.get(*name))
            .map(|name| FieldChange {
                field: name.clone(),
                read: read.get(name).cloned(),
                value: after.get(name).cloned(),
            })
            .collect();
        Ok(Self {
            changes,
            record: std::marker::PhantomData,
        })
    }

    /// Whether it sets nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    fn stamp(change: &FieldChange) -> bool {
        T::STAMPS.contains(&change.field.as_str())
    }

    fn against(&self, current: &T) -> Result<UpdateOutcome<T>> {
        let mut held = fields_of(current)?;
        let substantive: Vec<&FieldChange> =
            self.changes.iter().filter(|c| !Self::stamp(c)).collect();
        let considered = if substantive.is_empty() {
            self.changes.iter().collect()
        } else {
            substantive.clone()
        };
        if considered
            .iter()
            .all(|c| held.get(&c.field) == c.value.as_ref())
        {
            return Ok(UpdateOutcome::Held);
        }
        if let Some(clash) = substantive.iter().find(|c| {
            let now = held.get(&c.field);
            now != c.value.as_ref() && now != c.read.as_ref()
        }) {
            return Ok(UpdateOutcome::Clash(clash.field.clone()));
        }
        for change in &self.changes {
            match &change.value {
                Some(value) => held.insert(change.field.clone(), value.clone()),
                None => held.remove(&change.field),
            };
        }
        if let Some(version) = current.version() {
            held.insert(
                // ast-grep-ignore: record-version-set-by-store-reads-rust
                RecordVersion::READ_FIELD.into(),
                Value::from(version.as_str()),
            );
        }
        serde_json::from_value(Value::Object(held))
            .map(UpdateOutcome::Write)
            .map_err(|e| Error::failed(format!("an updated record can't be read: {e}")))
    }
}

/// One record write a decision makes (docs/store-writes-design.md §1): each can be written again with the effect of
/// once, so a batch stopped halfway is finished by writing it again from the start.
#[derive(Debug, Clone, PartialEq)]
pub enum RecordWrite {
    CreateTask(Box<Task>),
    UpdateTask(TaskId, FieldChanges<Task>),
    RemoveTask(TaskId),
    UpdateProject(ProjectUid, FieldChanges<Project>),
    CreateSprint(Sprint),
    UpdateSprint(SprintId, FieldChanges<Sprint>),
    DeleteSprint(SprintId),
    CreateRelease(Release),
    UpdateRelease(ReleaseId, FieldChanges<Release>),
}

impl RecordWrite {
    fn rank(&self) -> u8 {
        match self {
            Self::UpdateProject(..) => 0,
            Self::CreateSprint(_)
            | Self::UpdateSprint(..)
            | Self::CreateRelease(_)
            | Self::UpdateRelease(..) => 1,
            Self::CreateTask(_) => 2,
            Self::UpdateTask(..) => 3,
            Self::RemoveTask(_) => 4,
            Self::DeleteSprint(_) => 5,
        }
    }

    fn apply(&self, store: &TaskStore) -> Result<()> {
        match self {
            Self::CreateTask(task) => {
                let id = task
                    .id()
                    .ok_or_else(|| Error::Invalid("a task is made with its ID".into()))?;
                create(store.task_dao()?, id, &**task)
            }
            Self::UpdateTask(id, changes) => update(store.task_dao()?, id, changes),
            Self::RemoveTask(id) => delete(store.task_dao()?, id),
            Self::UpdateProject(id, changes) => update(store.project_dao()?, id, changes),
            Self::CreateSprint(sprint) => create(store.sprint_dao()?, sprint.id(), sprint),
            Self::UpdateSprint(id, changes) => update(store.sprint_dao()?, id, changes),
            Self::DeleteSprint(id) => delete(store.sprint_dao()?, id),
            Self::CreateRelease(release) => create(store.release_dao()?, release.id(), release),
            Self::UpdateRelease(id, changes) => update(store.release_dao()?, id, changes),
        }
    }
}

/// A change to the claims in the clone's local record, written after the store.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaimChange {
    Set(TaskId, Claim),
    Remove(TaskId),
}

fn holds<T: Record>(kept: &T, made: &T) -> Result<bool> {
    let kept = fields_of(kept)?;
    Ok(fields_of(made)?
        .iter()
        .all(|(field, value)| kept.get(field) == Some(value)))
}

fn create<T: Record, I: Display>(mut dao: impl Dao<T, Id = I>, id: &I, record: &T) -> Result<()> {
    match dao.read(id)? {
        None => dao.create(record).map(drop),
        Some(kept) if holds(&kept, record)? => Ok(()),
        Some(_) => Err(Error::Conflict(format!(
            "another record was made as {id} since this command read"
        ))),
    }
}

fn update<T: Record, I: Display>(
    mut dao: impl Dao<T, Id = I>,
    id: &I,
    changes: &FieldChanges<T>,
) -> Result<()> {
    for _ in 0..TRIES {
        let current = dao
            .read(id)?
            .ok_or_else(|| Error::Conflict(format!("{id} is gone since this command read it")))?;
        match changes.against(&current)? {
            UpdateOutcome::Held => return Ok(()),
            UpdateOutcome::Clash(field) => {
                return Err(Error::Conflict(format!(
                    "{id}'s {field} was changed by another write since this command read it"
                )));
            }
            UpdateOutcome::Write(merged) => match dao.update(&merged) {
                Err(Error::Conflict(_)) => {}
                written => return written.map(drop),
            },
        }
    }
    Err(Error::Conflict(format!(
        "{id} kept changing while this command wrote it"
    )))
}

fn delete<T, I>(mut dao: impl Dao<T, Id = I>, id: &I) -> Result<()> {
    match dao.delete(id) {
        Err(Error::NotFound(_)) => Ok(()),
        done => done,
    }
}

/// Write `writes` to `store` in one batch, in the order that leaves the fewest odd states when it stops halfway: the
/// project, then sprints and releases made or changed, then tasks made, changed and removed, then sprints deleted;
/// in the order given within each. Each write is done when the store holds it already, so writing them again
/// finishes what an earlier attempt began.
///
/// # Errors
/// `Conflict` when another write set one of the same fields, or made a different record with the same ID, since the
/// decision read (decide again); the store can't be read or written.
pub fn write_records(store: &TaskStore, writes: &[RecordWrite]) -> Result<()> {
    let mut ordered: Vec<&RecordWrite> = writes.iter().collect();
    ordered.sort_by_key(|write| write.rank());
    store.batch(|store| ordered.iter().try_for_each(|write| write.apply(store)))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
