use std::fmt::Display;

use atm_common::{
    Claim, Error, Project, ProjectUid, RecordFields, Release, ReleaseId, Result, Sprint, SprintId,
    Task, TaskId,
};
use atm_db::{Dao, TaskStore};

use super::TRIES;

/// The fields an update of a `T` sets, each to a value (never "add one" or "toggle"), with what each held when the
/// record was read: so it can be written again with the effect of once (docs/store-writes-design.md §4).
#[derive(Debug, Clone, PartialEq)]
pub struct FieldChanges<T: RecordFields> {
    read: Box<T>,
    after: Box<T>,
    fields: Vec<T::Field>,
}

enum UpdateOutcome<T> {
    Held,
    Write(T),
    Clash(&'static str),
}

impl<T: RecordFields> FieldChanges<T> {
    /// The fields `after` sets that `read`, the record as read, held otherwise.
    #[must_use]
    pub fn between(read: &T, after: &T) -> Self {
        let fields = T::FIELDS
            .iter()
            .copied()
            .filter(|field| !read.same_field(after, *field))
            .collect();
        Self {
            read: Box::new(read.clone()),
            after: Box::new(after.clone()),
            fields,
        }
    }

    /// Whether it sets nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// The fields it sets, in the order the record declares them.
    #[must_use]
    pub fn fields(&self) -> &[T::Field] {
        &self.fields
    }

    fn against(&self, current: &T) -> UpdateOutcome<T> {
        let substantive: Vec<T::Field> = self
            .fields
            .iter()
            .copied()
            .filter(|field| !T::STAMPS.contains(field))
            .collect();
        let considered = if substantive.is_empty() {
            &self.fields
        } else {
            &substantive
        };
        if considered
            .iter()
            .all(|field| current.same_field(&self.after, *field))
        {
            return UpdateOutcome::Held;
        }
        if let Some(clash) = substantive.iter().find(|field| {
            !current.same_field(&self.after, **field) && !current.same_field(&self.read, **field)
        }) {
            return UpdateOutcome::Clash(T::field_name(*clash));
        }
        let mut merged = current.clone();
        for field in &self.fields {
            merged.take_field(&self.after, *field);
        }
        UpdateOutcome::Write(merged)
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

/// What a decision decided (docs/store-writes-design.md §1): its outcome, the record writes it makes and the claim
/// changes after them.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision<T> {
    pub outcome: T,
    pub writes: Vec<RecordWrite>,
    pub claims: Vec<ClaimChange>,
}

impl<T> Decision<T> {
    /// `outcome`, with nothing to write.
    #[must_use]
    pub fn unchanged(outcome: T) -> Self {
        Self {
            outcome,
            writes: Vec::new(),
            claims: Vec::new(),
        }
    }

    /// `outcome`, with `writes` to make.
    #[must_use]
    pub fn writing(outcome: T, writes: Vec<RecordWrite>) -> Self {
        Self {
            outcome,
            writes,
            claims: Vec::new(),
        }
    }
}

/// A change to the claims in the clone's local record, written after the store.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaimChange {
    Set(TaskId, Claim),
    Remove(TaskId),
}

fn holds<T: RecordFields>(kept: &T, made: &T) -> bool {
    T::FIELDS
        .iter()
        .filter(|field| !T::STAMPS.contains(field))
        .all(|field| kept.same_field(made, *field))
}

fn create<T: RecordFields, I: Display>(
    mut dao: impl Dao<T, Id = I>,
    id: &I,
    record: &T,
) -> Result<()> {
    match dao.read(id)? {
        None => dao.create(record).map(drop),
        Some(kept) if holds(&kept, record) => Ok(()),
        Some(_) => Err(Error::Conflict(format!(
            "another record was made as {id} since this command read"
        ))),
    }
}

fn update<T: RecordFields, I: Display>(
    mut dao: impl Dao<T, Id = I>,
    id: &I,
    changes: &FieldChanges<T>,
) -> Result<()> {
    for _ in 0..TRIES {
        let current = dao
            .read(id)?
            .ok_or_else(|| Error::Conflict(format!("{id} is gone since this command read it")))?;
        match changes.against(&current) {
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
