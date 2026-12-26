use std::collections::HashMap;

use atm_common::keys::key_of;
use atm_common::{
    ChangeCursor, Instant, Kind, ProjectRecord, ReleaseId, Result, SprintId, Task, TaskId, TaskKey,
    Vocabulary,
};
use atm_db::{Change, Dao, Field, FieldValue, Query, TaskPlace};

use crate::project::Project;
use crate::work::Span;

const KEPT_FIELDS: [&str; 17] = [
    "id",
    "key",
    "number",
    "name",
    "status",
    "sprint",
    "phase",
    "release",
    "created_at",
    "updated_at",
    "started_at",
    "completed_at",
    "skipped_at",
    "pr",
    "merged_at",
    "with",
    "collection",
];

#[derive(Debug, Clone)]
pub(crate) struct TaskFacts {
    pub task: Task,
    pub kind: Option<Kind>,
    pub sprint: Option<SprintId>,
    pub release: Option<ReleaseId>,
    pub key: Option<TaskKey>,
    pub archived: bool,
    pub spans: Vec<Span>,
    pub last_activity: Option<Instant>,
}

fn kept_fields_of(task: &Task, name_cap: usize) -> Task {
    let mut value = serde_json::to_value(task).unwrap_or_default();
    if let serde_json::Value::Object(fields) = &mut value {
        fields.retain(|name, _| KEPT_FIELDS.contains(&name.as_str()));
        if let Some(serde_json::Value::String(name)) = fields.get_mut("name") {
            *name = super::capped_to(name, name_cap);
        }
    }
    serde_json::from_value(value).unwrap_or_else(|_| task.clone())
}

impl TaskFacts {
    fn of(task: &Task, shown: &FactsContext, archived: bool) -> Self {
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
            last_activity: super::activity_times(task)
                .chain(task.notes().filter_map(atm_common::task::Note::at))
                .max(),
            task: kept_fields_of(task, super::NAME_CAP),
        }
    }

    pub fn id(&self) -> Option<&TaskId> {
        self.task.id()
    }
}

struct FactsContext<'a> {
    vocab: &'a Vocabulary,
    record: &'a ProjectRecord,
    now: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Telling {
    Applied,
    ReadAgain,
}

fn finished(kind: Option<Kind>) -> bool {
    matches!(kind, Some(Kind::Done | Kind::Skipped))
}

/// A project's finished and archived tasks as its card counts them, kept up to date by the changes its store tells.
#[derive(Debug, Clone)]
pub struct ProjectHistory {
    tasks: HashMap<TaskId, TaskFacts>,
    cursor: ChangeCursor,
}

impl ProjectHistory {
    /// `project`'s, read whole: its finished working tasks and its archive.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn read(project: &Project) -> Result<Self> {
        let data = project.data();
        let cursor = data.store().cursor()?;
        let vocab = &data.vocabulary()?;
        let record = &data.settings()?;
        let shown = FactsContext {
            vocab,
            record,
            now: project.now(),
        };
        let finished_statuses = [Kind::Done, Kind::Skipped]
            .into_iter()
            .flat_map(|kind| vocab.statuses_of(kind))
            .map(|status| FieldValue::Text(status.as_str().to_owned()))
            .collect();
        let status = Field::named("status");
        let mut tasks = HashMap::new();
        for task in data.tasks(&Query::new().in_places(&[TaskPlace::Archive]))? {
            if let Some(id) = task.id().cloned() {
                tasks.insert(id, TaskFacts::of(&task, &shown, true));
            }
        }
        for task in data.tasks(&Query::new().one_of(status, finished_statuses))? {
            if let Some(id) = task.id().cloned() {
                tasks.insert(id, TaskFacts::of(&task, &shown, false));
            }
        }
        Ok(Self { tasks, cursor })
    }

    /// `self`, told what changed in `project` since it was read: read again when the store can't say, or the project's
    /// settings, sprints or releases changed (what a task's facts are worked out with).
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
        let vocab = &data.vocabulary()?;
        let record = &data.settings()?;
        let shown = FactsContext {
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

    fn told(&mut self, changes: Vec<Change<Task, TaskId>>, shown: &FactsContext) -> Telling {
        for change in changes {
            match change {
                Change::Reset => return Telling::ReadAgain,
                Change::Removed(id) => {
                    self.tasks.remove(&id);
                }
                Change::Kept(task) => {
                    let Some(id) = task.id().cloned() else {
                        continue;
                    };
                    if finished(task.kind(shown.vocab)) {
                        self.tasks.insert(id, TaskFacts::of(&task, shown, false));
                    } else {
                        self.tasks.remove(&id);
                    }
                }
            }
        }
        Telling::Applied
    }

    pub(crate) fn tasks(&self) -> impl Iterator<Item = &TaskFacts> {
        self.tasks.values()
    }
}

#[cfg(test)]
mod tests;
