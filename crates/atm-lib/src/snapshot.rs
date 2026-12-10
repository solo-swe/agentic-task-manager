//! The project's task data as the REST API and `atm task list --json --all` serve it, in one snapshot, and the stamp
//! its `ETag`s are made from.

use atm_common::Result;
use atm_common::archive::ArchiveHint;
use atm_common::vocabulary::Vocabulary;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::project::Project;
use crate::query::TaskView;
use crate::releases::ReleaseView;
use crate::sprints::SprintViews;
use crate::vocabulary::VocabularyView;

/// The project's tasks as the REST API's v1 route gives them (docs/multi-project-api.md §2.5), in one snapshot, served
/// in this order.
#[derive(Debug, Clone, Serialize)]
pub struct TaskSnapshot {
    /// `meta` as read (a tolerant read leaves out what doesn't work), passed on whole: an empty object when it is
    /// empty or not one.
    pub meta: Map<String, Value>,
    /// As atm resolved it.
    pub vocabulary: VocabularyView,
    /// With their figures.
    pub sprints: SprintViews,
    /// With their figures.
    pub releases: Vec<ReleaseView>,
    /// How big the task data is.
    pub bytes: u64,
    /// The tasks the filters keep, each with what atm derives for it.
    pub tasks: Vec<TaskView>,
    /// What a tolerant read found wrong with the file.
    pub problems: Vec<String>,
    /// For the working tasks, when atm suggests archiving (CLI-5.1: they are over the threshold).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_hint: Option<ArchiveHint>,
}

impl Default for TaskSnapshot {
    /// An empty project's: no meta, the default vocabulary, nothing else.
    fn default() -> Self {
        let meta = Map::new();
        let vocabulary = Vocabulary::of_meta(&meta).expect("the defaults are a vocabulary");
        Self {
            vocabulary: crate::vocabulary::served(&vocabulary, &meta),
            meta,
            sprints: SprintViews {
                sprints: Vec::new(),
                backlog: 0,
                from_phases: false,
            },
            releases: Vec::new(),
            bytes: 0,
            tasks: Vec::new(),
            problems: Vec::new(),
            archive_hint: None,
        }
    }
}

/// The project's tasks the filters keep, with its meta, vocabulary, sprints, releases and size in the same snapshot.
///
/// # Errors
/// A filter naming no such sprint or release (exit code 2), task data that can't be read.
pub fn task_snapshot(project: &Project, filters: &crate::query::Filters) -> Result<TaskSnapshot> {
    let store = project.store();
    let meta = store
        .document()?
        .stored_meta()
        .filter(|m| atm_common::py::truthy(m))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let archive_hint = if filters.archived {
        None
    } else {
        atm_common::archive::archive_hint(
            store.document()?,
            store.vocabulary()?,
            store.sizes().0,
            project.now(),
        )
    };
    Ok(TaskSnapshot {
        vocabulary: crate::vocabulary::served(store.vocabulary()?, &meta),
        meta,
        sprints: crate::sprints::sprint_views(project)?,
        releases: crate::releases::release_views(project)?,
        bytes: store.sizes().0,
        tasks: crate::query::task_views(project, filters)?,
        problems: crate::query::read_problems(project)?,
        archive_hint,
    })
}

/// What changes when the project's data does (`{tasks, archive, claims, head, copies}`), for the REST API's `ETag`s.
#[must_use]
pub fn project_stamp(project: &Project) -> Value {
    project.store().stamp()
}

#[cfg(test)]
mod tests;
