use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use atm_common::keys::key_of;
use atm_common::search::SearchText;
use atm_common::{
    ChangeCursor, Collection, Instant, Kind, ProjectRecord, ReleaseId, Result, SprintId, Task,
    TaskId, TaskKey, Vocabulary,
};
use atm_db::{Change, Dao, Query, TaskPlace};

use crate::project::{CollectionData, Project};
use crate::work::Span;

const KEPT_FIELDS: [&str; 41] = [
    "commits",
    "sprint_review",
    "attempts",
    "review_rounds",
    "blocks",
    "review_state",
    "reviewed_at",
    "waiting_on",
    "commit",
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
pub(crate) struct DigestEntry {
    pub task: Task,
    pub kind: Option<Kind>,
    pub sprint: Option<SprintId>,
    pub release: Option<ReleaseId>,
    pub key: Option<TaskKey>,
    pub archived: bool,
    pub spans: Vec<Span>,
    pub last_activity: Option<Instant>,
    pub resolution: Option<atm_common::TaskResolution>,
    pub outcome: Option<String>,
}

fn kept_fields_of(task: &Task) -> Task {
    let mut value = serde_json::to_value(task).unwrap_or_default();
    if let serde_json::Value::Object(fields) = &mut value {
        fields.retain(|name, _| KEPT_FIELDS.contains(&name.as_str()));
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

impl DigestEntry {
    fn of(task: &Task, shown: &DigestContext, archived: bool) -> Self {
        let vocab = shown.vocab;
        Self {
            kind: task.kind(vocab),
            sprint: vocab.sprint_of(task).map(|s| s.id().clone()),
            release: vocab.effective_release(task).cloned(),
            key: key_of(shown.settings, task),
            archived,
            spans: crate::work::work_of(vocab, task, shown.now)
                .map(|work| work.spans)
                .unwrap_or_default(),
            last_activity: last_activity_of(task),
            resolution: crate::query::task_resolution(vocab, task),
            outcome: crate::releases::outcome_of(task),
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

struct DigestContext<'a> {
    vocab: &'a Vocabulary,
    settings: &'a atm_common::Project,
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
pub struct TaskDigest {
    tasks: HashMap<TaskId, DigestEntry>,
    cursor: ChangeCursor,
}

impl TaskDigest {
    /// `project`'s collection, read whole.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn read(project: &Project) -> Result<Self> {
        let data = project.data();
        let cursor = data.store().cursor()?;
        let vocab = &data.vocabulary()?;
        let settings = &data.settings(&project.settings()?);
        let shown = DigestContext {
            vocab,
            settings,
            now: project.now(),
        };
        let mut tasks = HashMap::new();
        for task in data.tasks(&Query::new().in_places(&[TaskPlace::Archive]))? {
            if let Some(id) = task.id().cloned() {
                tasks.insert(id, DigestEntry::of(&task, &shown, true));
            }
        }
        for task in data.tasks(&Query::new())? {
            if let Some(id) = task.id().cloned() {
                tasks.insert(id, DigestEntry::of(&task, &shown, false));
            }
        }
        Ok(Self { tasks, cursor })
    }

    /// `digest`, told what changed in `project` since it was read: read again when the store can't say, or the
    /// project's settings, sprints or releases changed (what a task's digested values are worked out with). Unchanged,
    /// the same digest; changed while others still read it, a copy.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn caught_up(digest: Arc<Self>, project: &Project) -> Result<Arc<Self>> {
        let data = project.data();
        let view = data.view();
        let settings = view.project_dao()?.changes(&digest.cursor)?;
        let sprints = view.sprint_dao()?.changes(&digest.cursor)?;
        let releases = view.release_dao()?.changes(&digest.cursor)?;
        if !(settings.changes.is_empty()
            && sprints.changes.is_empty()
            && releases.changes.is_empty())
        {
            return Ok(Arc::new(Self::read(project)?));
        }
        let told = view.task_dao()?.changes(&digest.cursor)?;
        if told.changes.is_empty() {
            return Ok(digest);
        }
        let vocab = &data.vocabulary()?;
        let shown = DigestContext {
            vocab,
            settings: &data.settings(&project.settings()?),
            now: project.now(),
        };
        let mut digest = Arc::unwrap_or_clone(digest);
        if digest.told(told.changes, &shown) == Telling::ReadAgain {
            return Ok(Arc::new(Self::read(project)?));
        }
        digest.cursor = settings.cursor;
        Ok(Arc::new(digest))
    }

    fn told(&mut self, changes: Vec<Change<Task, TaskId>>, shown: &DigestContext) -> Telling {
        for change in changes {
            match change {
                Change::Reset => return Telling::ReadAgain,
                Change::Removed(id) => {
                    self.tasks.remove(&id);
                }
                Change::Kept(task) => {
                    if let Some(id) = task.id().cloned() {
                        self.tasks.insert(id, DigestEntry::of(&task, shown, false));
                    }
                }
            }
        }
        Telling::Applied
    }

    pub(crate) fn tasks(&self) -> impl Iterator<Item = &DigestEntry> {
        self.tasks.values()
    }

    pub(crate) fn waiting_answers(
        &self,
        project: &Project,
        vocab: &Vocabulary,
    ) -> HashMap<TaskId, crate::waiting::Answer> {
        let working: Vec<&Task> = self
            .tasks()
            .filter(|t| !t.archived)
            .map(|t| &t.task)
            .collect();
        let archived = |id: &TaskId| -> Result<Option<Task>> {
            Ok(self
                .tasks
                .get(id)
                .filter(|t| t.archived)
                .map(|t| t.task.clone()))
        };
        let runtime = project.runtime();
        let foreign = |other: &atm_common::ForeignReference| crate::foreign::status(runtime, other);
        self.tasks()
            .filter_map(|entry| {
                let task = &entry.task;
                let todo = entry.kind == Some(Kind::Todo) && !entry.archived;
                let waiting_for: Vec<atm_common::TaskReference> = if todo {
                    atm_common::rules::unfinished_dependencies(
                        vocab, &working, task, &archived, &foreign,
                    )
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(d, _)| d)
                    .collect()
                } else {
                    Vec::new()
                };
                let answer = crate::waiting::of(
                    vocab,
                    task,
                    crate::waiting::Context {
                        ready: todo && waiting_for.is_empty(),
                        waiting_for: &waiting_for,
                        in_scope: crate::waiting::in_active_scope(vocab, task),
                    },
                );
                Some((entry.id()?.clone(), answer))
            })
            .collect()
    }
}

impl DigestEntry {
    pub(crate) fn work_now(&self, vocab: &Vocabulary, now: Instant) -> Option<crate::work::Work> {
        if self.finished() {
            return (!self.spans.is_empty()).then(|| crate::work::Work {
                spans: self.spans.clone(),
                live: false,
            });
        }
        crate::work::work_of(vocab, &self.task, now)
    }
}

/// Each project's task digests the service keeps, one per collection, each caught up when asked for; and the tasks
/// its latest searches found, and the sprints an unmigrated project's phases make, while nothing was written since.
#[derive(Default)]
pub struct TaskDigests {
    kept: Mutex<HashMap<DigestKey, Arc<DigestSlot>>>,
    found: Mutex<HashMap<SearchKey, Arc<SearchSlot>>>,
    planned: Mutex<HashMap<VersionKey, Arc<PlanSlot>>>,
}

#[derive(Default)]
struct SearchSlot {
    ids: Mutex<Option<Vec<TaskId>>>,
}

#[derive(Default)]
struct PlanSlot {
    plan: Mutex<Option<Arc<PhasePlan>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct VersionKey {
    digest: DigestKey,
    cursor: ChangeCursor,
}

const KEPT_PLANS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SearchKey {
    digest: DigestKey,
    cursor: ChangeCursor,
    text: String,
}

const KEPT_SEARCHES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct DigestKey {
    project: String,
    collection: Collection,
}

#[derive(Default)]
struct DigestSlot {
    digest: Mutex<Option<Arc<TaskDigest>>>,
}

impl TaskDigests {
    /// `f` of the digest of `project`'s collection, kept under `key`: read on first use, caught up after. Two requests
    /// on one digest take turns only to catch it up; they read it at once.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn with<T>(
        &self,
        key: &str,
        project: &Project,
        f: impl FnOnce(&TaskDigest) -> Result<T>,
    ) -> Result<T> {
        let slot = self
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(DigestKey {
                project: key.to_owned(),
                collection: project.collection(),
            })
            .or_default()
            .clone();
        let digest = {
            let mut held = slot.digest.lock().unwrap_or_else(PoisonError::into_inner);
            let digest = match held.take() {
                Some(digest) => TaskDigest::caught_up(digest, project)?,
                None => Arc::new(TaskDigest::read(project)?),
            };
            *held = Some(Arc::clone(&digest));
            digest
        };
        f(&digest)
    }

    /// The tasks of the collection `data` that `text` finds ([`CollectionData::search`]), kept under `key` until its
    /// store is written to (ATM-1360): the parts of a page searched at once ask its store once, the others waiting for
    /// that answer. An answer that fails is not kept.
    ///
    /// # Errors
    /// When the task data can't be read or searched.
    pub fn found(
        &self,
        key: &str,
        data: &CollectionData<'_>,
        text: &SearchText,
    ) -> Result<Vec<TaskId>> {
        let search_key = SearchKey {
            digest: DigestKey {
                project: key.to_owned(),
                collection: data.collection(),
            },
            cursor: data.store().cursor()?,
            text: text.to_string(),
        };
        let slot = {
            let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
            if found.len() >= KEPT_SEARCHES && !found.contains_key(&search_key) {
                found.clear();
            }
            Arc::clone(found.entry(search_key).or_default())
        };
        let mut held = slot.ids.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(ids) = held.as_ref() {
            return Ok(ids.clone());
        }
        let ids = data.search(text)?;
        *held = Some(ids.clone());
        Ok(ids)
    }

    pub(crate) fn phase_plan(
        &self,
        key: &str,
        data: &CollectionData<'_>,
        plan: impl FnOnce() -> PhasePlan,
    ) -> Result<Arc<PhasePlan>> {
        let version = VersionKey {
            digest: DigestKey {
                project: key.to_owned(),
                collection: data.collection(),
            },
            cursor: data.store().cursor()?,
        };
        let slot = {
            let mut planned = self.planned.lock().unwrap_or_else(PoisonError::into_inner);
            if planned.len() >= KEPT_PLANS && !planned.contains_key(&version) {
                planned.clear();
            }
            Arc::clone(planned.entry(version).or_default())
        };
        let mut held = slot.plan.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Arc::clone(held.get_or_insert_with(|| Arc::new(plan()))))
    }
}

#[derive(Debug)]
pub(crate) struct PhasePlan {
    pub vocabulary: Vocabulary,
    pub record: ProjectRecord,
    pub archived: Vec<Task>,
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
