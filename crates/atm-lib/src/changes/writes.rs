use std::collections::{HashMap, HashSet};
use std::fmt::Display;

use atm_common::hlc::Hlc;
use atm_common::project::ProjectField;
use atm_common::task::TaskField;
use atm_common::{
    Claim, ClockedRecord, Collection, Error, Instant, Project, ProjectRecord, ProjectUid,
    RecordFields, Release, ReleaseId, ReplicaId, Result, Sprint, SprintId, Task, TaskId,
};
use atm_db::{Dao, TaskPlace, TaskStore};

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

    /// The same, setting none of `kept`.
    #[must_use]
    pub fn without(mut self, kept: &[T::Field]) -> Self {
        self.fields.retain(|field| !kept.contains(field));
        self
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
    CreateTask(TaskPlace, Box<Task>),
    UpdateTask(TaskPlace, TaskId, FieldChanges<Task>),
    RemoveTask(TaskPlace, TaskId),
    UpdateProject(ProjectUid, FieldChanges<Project>),
    CreateSprint(Sprint),
    UpdateSprint(SprintId, FieldChanges<Sprint>),
    RenameSprint(SprintId, Sprint),
    DeleteSprint(SprintId),
    CreateRelease(Release),
    UpdateRelease(ReleaseId, FieldChanges<Release>),
    DeleteRelease(ReleaseId),
}

impl RecordWrite {
    fn rank(&self) -> u8 {
        match self {
            Self::UpdateProject(..) => 0,
            Self::CreateSprint(_)
            | Self::UpdateSprint(..)
            | Self::RenameSprint(..)
            | Self::CreateRelease(_)
            | Self::UpdateRelease(..) => 1,
            Self::CreateTask(..) => 2,
            Self::UpdateTask(..) => 3,
            Self::RemoveTask(..) => 4,
            Self::DeleteSprint(_) | Self::DeleteRelease(_) => 5,
        }
    }

    fn apply(&self, store: &TaskStore, origin: Option<&WriteOrigin>) -> Result<()> {
        let stamp_task = |task: &mut Task, fields: &[TaskField]| {
            if let Some(origin) = origin {
                task.stamp(fields, origin.at, &origin.replica);
            }
        };
        match self {
            Self::CreateTask(place, task) => {
                let id = task
                    .id()
                    .ok_or_else(|| Error::Invalid("a task is made with its ID".into()))?;
                let mut made = (**task).clone();
                let mut fields = unclocked(&made);
                fields.push(TaskField::UpdatedAt);
                stamp_task(&mut made, &fields);
                match place {
                    TaskPlace::Working => create(store.task_dao()?, id, &made),
                    TaskPlace::Archive => create(store.archive_dao()?, id, &made),
                }
            }
            Self::UpdateTask(place, id, changes) => match place {
                TaskPlace::Working => update(store.task_dao()?, id, changes, stamp_task),
                TaskPlace::Archive => update(store.archive_dao()?, id, changes, stamp_task),
            },
            Self::RemoveTask(place, id) => match (place, origin) {
                (TaskPlace::Working, Some(origin)) => mark_deleted(store.task_dao()?, id, origin),
                (TaskPlace::Working, None) => delete(store.task_dao()?, id),
                (TaskPlace::Archive, _) => delete(store.archive_dao()?, id),
            },
            Self::UpdateProject(id, changes) => update_project(store.project_dao()?, id, changes),
            Self::CreateSprint(sprint) => create(store.sprint_dao()?, sprint.id(), sprint),
            Self::UpdateSprint(id, changes) => update(store.sprint_dao()?, id, changes, unstamped),
            Self::RenameSprint(from, sprint) => {
                delete(store.sprint_dao()?, from)?;
                create(store.sprint_dao()?, sprint.id(), sprint)
            }
            Self::DeleteSprint(id) => delete(store.sprint_dao()?, id),
            Self::CreateRelease(release) => create(store.release_dao()?, release.id(), release),
            Self::UpdateRelease(id, changes) => {
                update(store.release_dao()?, id, changes, unstamped)
            }
            Self::DeleteRelease(id) => delete(store.release_dao()?, id),
        }
    }
}

pub(crate) fn random_id() -> ProjectUid {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::hash::RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    hasher.write_u32(std::process::id());
    ProjectUid::parse(&format!("{:08x}", hasher.finish() & 0xffff_ffff))
        .expect("eight hexadecimal digits are an ID")
}

impl RecordWrite {
    /// The write of the project's settings `after` in place of `read`, none when they are the same. Settings without
    /// an ID gain one with it: the first time atm writes a project that has none.
    #[must_use]
    pub fn project_update(read: &Project, after: &Project) -> Option<Self> {
        if FieldChanges::between(read, after)
            .without(COUNTERS)
            .is_empty()
        {
            return None;
        }
        let mut after = after.clone();
        let id = if let Some(id) = after.id() {
            id.clone()
        } else {
            let id = random_id();
            after.set_id(id.clone());
            id
        };
        Some(Self::UpdateProject(
            id,
            FieldChanges::between(read, &after).without(COUNTERS),
        ))
    }
}

const COUNTERS: &[ProjectField] = &[ProjectField::NextNumber, ProjectField::NextId];

fn by_id<'a, T, I: PartialEq>(
    entries: impl Iterator<Item = &'a T>,
    id: impl Fn(&T) -> Option<&I>,
    wanted: &I,
) -> Option<&'a T>
where
    T: 'a,
{
    entries.into_iter().find(|entry| id(entry) == Some(wanted))
}

/// The writes that make `read` into `after`, both as a decision read and decided them: the project's settings (their
/// counters aside: each store keeps its own), the sprints and releases made, changed or gone, and the tasks made,
/// changed or gone, matched by ID. The settings of a collection other than the tasks' aren't the project's, and
/// aren't written.
///
/// # Errors
/// A change to another collection's settings than its counters; a task without an ID.
pub fn record_writes(
    read: &ProjectRecord,
    after: &ProjectRecord,
    collection: Collection,
) -> Result<Vec<RecordWrite>> {
    let mut writes = Vec::new();
    if let Some(project) = RecordWrite::project_update(read.info(), after.info()) {
        if collection != Collection::Tasks {
            return Err(Error::failed(format!(
                "the {} collection's settings aren't the project's to write",
                collection.name()
            )));
        }
        writes.push(project);
    }
    writes.extend(sprint_writes(read, after));
    for release in after.release_entries() {
        match by_id(read.release_entries(), |r| Some(r.id()), release.id()) {
            None => writes.push(RecordWrite::CreateRelease(release.clone())),
            Some(held) if held != release => writes.push(RecordWrite::UpdateRelease(
                release.id().clone(),
                FieldChanges::between(held, release),
            )),
            Some(_) => {}
        }
    }
    for gone in read
        .release_entries()
        .filter(|r| by_id(after.release_entries(), |a| Some(a.id()), r.id()).is_none())
    {
        writes.push(RecordWrite::DeleteRelease(gone.id().clone()));
    }
    writes.extend(task_writes(
        TaskPlace::Working,
        read.tasks(),
        after.tasks(),
    )?);
    Ok(writes)
}

fn sprint_writes(read: &ProjectRecord, after: &ProjectRecord) -> Vec<RecordWrite> {
    let mut gone: Vec<&Sprint> = read
        .sprint_entries()
        .filter(|s| by_id(after.sprint_entries(), |a| Some(a.id()), s.id()).is_none())
        .collect();
    let same_name =
        |a: &SprintId, b: &SprintId| a.as_str().to_lowercase() == b.as_str().to_lowercase();
    let mut writes = Vec::new();
    for sprint in after.sprint_entries() {
        match by_id(read.sprint_entries(), |s| Some(s.id()), sprint.id()) {
            None => {
                let paired = gone
                    .iter()
                    .position(|g| same_name(g.id(), sprint.id()))
                    .or_else(|| (!gone.is_empty()).then_some(0));
                writes.push(match paired {
                    Some(at) => {
                        RecordWrite::RenameSprint(gone.remove(at).id().clone(), sprint.clone())
                    }
                    None => RecordWrite::CreateSprint(sprint.clone()),
                });
            }
            Some(held) if held != sprint => writes.push(RecordWrite::UpdateSprint(
                sprint.id().clone(),
                FieldChanges::between(held, sprint),
            )),
            Some(_) => {}
        }
    }
    writes.extend(
        gone.into_iter()
            .map(|g| RecordWrite::DeleteSprint(g.id().clone())),
    );
    writes
}

/// The writes that make the archived tasks `read` into `after`, matched by ID: those made there (moved into the
/// archive), changed, and gone from it (moved back, or deleted).
///
/// # Errors
/// A task without an ID, made or changed.
pub fn archive_writes(read: &[Task], after: &[Task]) -> Result<Vec<RecordWrite>> {
    task_writes(TaskPlace::Archive, read, after)
}

fn first_by_id(tasks: &[Task]) -> HashMap<&TaskId, &Task> {
    let mut found = HashMap::new();
    for task in tasks {
        if let Some(id) = task.id() {
            found.entry(id).or_insert(task);
        }
    }
    found
}

fn task_writes(place: TaskPlace, read: &[Task], after: &[Task]) -> Result<Vec<RecordWrite>> {
    let held_by_id = first_by_id(read);
    let kept_by_id = first_by_id(after);
    let mut writes = Vec::new();
    for task in after {
        let Some(id) = task.id() else {
            if read.contains(task) {
                continue;
            }
            return Err(Error::Invalid("a task is written with its ID".into()));
        };
        match held_by_id.get(id) {
            None => writes.push(RecordWrite::CreateTask(place, Box::new(task.clone()))),
            Some(held) if *held != task => writes.push(RecordWrite::UpdateTask(
                place,
                id.clone(),
                FieldChanges::between(held, task),
            )),
            Some(_) => {}
        }
    }
    let mut removed = HashSet::new();
    for gone in read {
        if let Some(id) = gone.id()
            && !kept_by_id.contains_key(id)
            && removed.insert(id)
        {
            writes.push(RecordWrite::RemoveTask(place, id.clone()));
        }
    }
    Ok(writes)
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

enum WriteStep {
    Done,
    Again,
}

fn write_onto<T: RecordFields, I: Display>(
    dao: &mut impl Dao<T, Id = I>,
    id: &I,
    changes: &FieldChanges<T>,
    current: &T,
    stamp: impl Fn(&mut T, &[T::Field]),
) -> Result<WriteStep> {
    match changes.against(current) {
        UpdateOutcome::Held => Ok(WriteStep::Done),
        UpdateOutcome::Clash(field) => Err(Error::Conflict(format!(
            "{id}'s {field} was changed by another write since this command read it"
        ))),
        UpdateOutcome::Write(mut merged) => {
            stamp(&mut merged, changes.fields());
            match dao.update(&merged) {
                Err(Error::Conflict(_)) => Ok(WriteStep::Again),
                written => written.map(|_| WriteStep::Done),
            }
        }
    }
}

fn unstamped<T: RecordFields>(_: &mut T, _: &[T::Field]) {}

fn unclocked(task: &Task) -> Vec<TaskField> {
    Task::FIELDS
        .iter()
        .copied()
        .filter(|field| task.field_text(*field) != "null")
        .filter(|field| {
            task.clocks()
                .and_then(|clocks| clocks.of(Task::field_name(*field)))
                .is_none()
        })
        .collect()
}

fn kept_changing(id: &impl Display) -> Error {
    Error::Conflict(format!("{id} kept changing while this command wrote it"))
}

fn update<T: RecordFields, I: Display>(
    mut dao: impl Dao<T, Id = I>,
    id: &I,
    changes: &FieldChanges<T>,
    stamp: impl Fn(&mut T, &[T::Field]),
) -> Result<()> {
    for _ in 0..TRIES {
        let current = dao
            .read(id)?
            .ok_or_else(|| Error::Conflict(format!("{id} is gone since this command read it")))?;
        if let WriteStep::Done = write_onto(&mut dao, id, changes, &current, &stamp)? {
            return Ok(());
        }
    }
    Err(kept_changing(id))
}

fn update_project(
    mut dao: impl Dao<Project, Id = ProjectUid>,
    id: &ProjectUid,
    changes: &FieldChanges<Project>,
) -> Result<()> {
    for _ in 0..TRIES {
        let held = dao
            .list(&atm_db::Query::new(), None)?
            .entries
            .into_iter()
            .next();
        let Some(current) = held else {
            return dao.create(&changes.after).map(drop);
        };
        if let Some(own) = current.id().filter(|own| *own != id) {
            return Err(Error::Conflict(format!(
                "the project's ID is {own} since this command read it, not {id}"
            )));
        }
        if let WriteStep::Done = write_onto(&mut dao, id, changes, &current, unstamped)? {
            return Ok(());
        }
    }
    Err(kept_changing(id))
}

fn mark_deleted(
    mut dao: impl Dao<Task, Id = TaskId>,
    id: &TaskId,
    origin: &WriteOrigin,
) -> Result<()> {
    for _ in 0..TRIES {
        let Some(mut task) = dao.read(id)? else {
            return Ok(());
        };
        task.delete_at(origin.at, &origin.replica);
        match dao.update(&task) {
            Err(Error::Conflict(_)) => {}
            written => return written.map(drop),
        }
    }
    Err(kept_changing(id))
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
    write_in_order(store, writes, None)
}

/// When and in which clone a decision's writes are made: what every task field they change is stamped with
/// (ADR-022).
#[derive(Debug, Clone)]
pub struct WriteOrigin {
    pub at: Instant,
    pub replica: ReplicaId,
}

/// A clock far ahead of this computer's time, and the task holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FarClock {
    pub clock: Hlc,
    pub task: TaskId,
}

/// The latest clock of the tasks `writes` were decided from (each update's task as read, each task made) when it is
/// far ahead of `now` ([`Hlc::far_ahead_of`]), with its task.
#[must_use]
pub fn clock_far_ahead(writes: &[RecordWrite], now: Instant) -> Option<FarClock> {
    writes
        .iter()
        .filter_map(|write| match write {
            RecordWrite::CreateTask(_, task) => Some((task.latest_clock()?, task.id()?.clone())),
            RecordWrite::UpdateTask(_, id, changes) => {
                Some((changes.read.latest_clock()?, id.clone()))
            }
            _ => None,
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .filter(|(latest, _)| latest.far_ahead_of(now))
        .map(|(clock, task)| FarClock { clock, task })
}

/// [`write_records`], each task field the writes set stamped with a clock of `origin`'s, later than every clock its
/// task holds: a task made, each of its fields that has no clock of its own yet (a task moved keeps its own).
///
/// # Errors
/// As [`write_records`].
pub fn write_stamped(
    store: &TaskStore,
    writes: &[RecordWrite],
    origin: &WriteOrigin,
) -> Result<()> {
    write_in_order(store, writes, Some(origin))
}

fn write_in_order(
    store: &TaskStore,
    writes: &[RecordWrite],
    origin: Option<&WriteOrigin>,
) -> Result<()> {
    let mut ordered: Vec<&RecordWrite> = writes.iter().collect();
    ordered.sort_by_key(|write| write.rank());
    store.batch(|store| {
        ordered
            .iter()
            .try_for_each(|write| write.apply(store, origin))
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
