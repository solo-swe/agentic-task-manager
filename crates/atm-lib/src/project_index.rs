use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use atm_common::keys::key_of;
use atm_common::{
    ChangeCursor, Collection, Instant, Kind, ProjectRecord, ReleaseId, Result, SprintId, Task,
    TaskId, TaskKey, Vocabulary,
};
use atm_db::{Change, Dao, Query, TaskPlace};

use crate::project::Project;
use crate::work::Span;

const NAME_CAP: usize = 80;

const KEPT_FIELDS: [&str; 32] = [
    "id",
    "key",
    "number",
    "name",
    "type",
    "status",
    "priority",
    "labels",
    "components",
    "sprint",
    "sprint_history",
    "phase",
    "release",
    "dependencies",
    "related",
    "duplicate_of",
    "from",
    "agent",
    "created_by",
    "started_by",
    "completed_by",
    "created_at",
    "updated_at",
    "started_at",
    "completed_at",
    "skipped_at",
    "review_requested_at",
    "blocked_at",
    "pr",
    "merged_at",
    "with",
    "collection",
];

#[derive(Debug, Clone)]
pub(crate) struct IndexedTask {
    pub task: Task,
    pub kind: Option<Kind>,
    pub sprint: Option<SprintId>,
    pub release: Option<ReleaseId>,
    pub key: Option<TaskKey>,
    pub archived: bool,
    pub spans: Vec<Span>,
    pub last_activity: Option<Instant>,
    pub resolution: Option<atm_common::TaskResolution>,
}

fn capped(name: &str) -> String {
    if name.chars().count() <= NAME_CAP {
        return name.to_string();
    }
    name.chars().take(NAME_CAP - 1).collect::<String>() + "…"
}

fn kept_fields_of(task: &Task) -> Task {
    let mut value = serde_json::to_value(task).unwrap_or_default();
    if let serde_json::Value::Object(fields) = &mut value {
        fields.retain(|name, _| KEPT_FIELDS.contains(&name.as_str()));
        if let Some(serde_json::Value::String(name)) = fields.get_mut("name") {
            *name = capped(name);
        }
    }
    serde_json::from_value(value).unwrap_or_else(|_| task.clone())
}

pub(crate) fn last_activity_of(task: &Task) -> Option<Instant> {
    [
        task.updated_at(),
        task.started_at(),
        task.completed_at(),
        task.review_requested_at(),
        task.blocked_at(),
        task.skipped_at(),
    ]
    .into_iter()
    .flatten()
    .chain(task.notes().filter_map(atm_common::task::Note::at))
    .max()
}

impl IndexedTask {
    fn of(task: &Task, shown: &IndexContext, archived: bool) -> Self {
        let vocab = shown.vocab;
        Self {
            kind: task.kind(vocab),
            sprint: vocab.sprint_of(task).map(|s| s.id().clone()),
            release: vocab.effective_release(task).cloned(),
            key: key_of(shown.record, task),
            archived,
            spans: crate::work::work_of(vocab, task, shown.now)
                .map(|work| work.spans)
                .unwrap_or_default(),
            last_activity: last_activity_of(task),
            resolution: crate::query::task_resolution(vocab, task),
            task: kept_fields_of(task),
        }
    }

    pub fn id(&self) -> Option<&TaskId> {
        self.task.id()
    }

    pub fn finished(&self) -> bool {
        matches!(self.kind, Some(Kind::Done | Kind::Skipped))
    }
}

struct IndexContext<'a> {
    vocab: &'a Vocabulary,
    record: &'a ProjectRecord,
    now: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Telling {
    Applied,
    ReadAgain,
}

/// A collection's tasks, the working ones and the archive's, as the dashboard's counts, charts and cards read them,
/// each with only the fields they read: read once, then kept up to date by the changes its store tells.
#[derive(Debug, Clone)]
pub struct ProjectIndex {
    tasks: HashMap<TaskId, IndexedTask>,
    cursor: ChangeCursor,
}

impl ProjectIndex {
    /// `project`'s collection, read whole.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn read(project: &Project) -> Result<Self> {
        let data = project.data();
        let cursor = data.store().cursor()?;
        let vocab = &data.vocabulary()?;
        let record = &data.settings()?;
        let shown = IndexContext {
            vocab,
            record,
            now: project.now(),
        };
        let mut tasks = HashMap::new();
        for task in data.tasks(&Query::new().in_places(&[TaskPlace::Archive]))? {
            if let Some(id) = task.id().cloned() {
                tasks.insert(id, IndexedTask::of(&task, &shown, true));
            }
        }
        for task in data.tasks(&Query::new())? {
            if let Some(id) = task.id().cloned() {
                tasks.insert(id, IndexedTask::of(&task, &shown, false));
            }
        }
        Ok(Self { tasks, cursor })
    }

    /// `self`, told what changed in `project` since it was read: read again when the store can't say, or the project's
    /// settings, sprints or releases changed (what a task's indexed values are worked out with).
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn caught_up(mut self, project: &Project) -> Result<Self> {
        let data = project.data();
        let view = data.view();
        let settings = view.project_dao()?.changes(&self.cursor)?;
        let sprints = view.sprint_dao()?.changes(&self.cursor)?;
        let releases = view.release_dao()?.changes(&self.cursor)?;
        if !(settings.changes.is_empty()
            && sprints.changes.is_empty()
            && releases.changes.is_empty())
        {
            return Self::read(project);
        }
        let told = view.task_dao()?.changes(&self.cursor)?;
        if told.changes.is_empty() {
            return Ok(self);
        }
        let vocab = &data.vocabulary()?;
        let record = &data.settings()?;
        let shown = IndexContext {
            vocab,
            record,
            now: project.now(),
        };
        if self.told(told.changes, &shown) == Telling::ReadAgain {
            return Self::read(project);
        }
        self.cursor = settings.cursor;
        Ok(self)
    }

    fn told(&mut self, changes: Vec<Change<Task, TaskId>>, shown: &IndexContext) -> Telling {
        for change in changes {
            match change {
                Change::Reset => return Telling::ReadAgain,
                Change::Removed(id) => {
                    self.tasks.remove(&id);
                }
                Change::Kept(task) => {
                    if let Some(id) = task.id().cloned() {
                        self.tasks.insert(id, IndexedTask::of(&task, shown, false));
                    }
                }
            }
        }
        Telling::Applied
    }

    pub(crate) fn tasks(&self) -> impl Iterator<Item = &IndexedTask> {
        self.tasks.values()
    }
}

/// Each project's indexes the service keeps, one per collection, each caught up when asked for.
#[derive(Default)]
pub struct KeptIndexes {
    kept: Mutex<HashMap<IndexKey, Arc<IndexSlot>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct IndexKey {
    project: String,
    collection: Collection,
}

#[derive(Default)]
struct IndexSlot {
    index: Mutex<Option<ProjectIndex>>,
}

impl KeptIndexes {
    /// `f` of the index of `project`'s collection, kept under `key`: read on first use, caught up after. Two requests on
    /// one index take turns; on another, they don't wait.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn with<T>(
        &self,
        key: &str,
        project: &Project,
        f: impl FnOnce(&ProjectIndex) -> Result<T>,
    ) -> Result<T> {
        let slot = self
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(IndexKey {
                project: key.to_owned(),
                collection: project.collection(),
            })
            .or_default()
            .clone();
        let mut held = slot.index.lock().unwrap_or_else(PoisonError::into_inner);
        let index = match held.take() {
            Some(index) => index.caught_up(project)?,
            None => ProjectIndex::read(project)?,
        };
        let answer = f(&index);
        *held = Some(index);
        answer
    }
}

#[cfg(test)]
mod tests;
