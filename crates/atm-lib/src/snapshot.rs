use atm_common::archive::{ArchiveHint, ArchiveMode};
use atm_common::collection::Feature;
use atm_common::task_page::ListCount;
use atm_common::vocabulary::Vocabulary;
use atm_common::{Collection, Result};
use serde::Serialize;

use crate::project::Project;
use crate::query::TaskView;
use crate::releases::ReleaseView;
use crate::sprints::SprintViews;
use crate::vocabulary::VocabularyView;

/// The project's tasks as the REST API's v1 route gives them (docs/multi-project-api.md §2.5), in one snapshot, served
/// in this order.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct TaskSnapshot {
    /// The collection its tasks are of (ADR-019), and the features its policy turns on: what the dashboard shows of
    /// them (an inbox item has no sprint, priority, claim or review).
    pub collection: Collection,
    pub features: &'static [Feature],
    /// Whether its store keeps an archive: the dashboard shows the archive's views only where one is (ATM-1216).
    pub archive: ArchiveMode,
    /// The project's settings as read (a tolerant read leaves out what doesn't work), served as the file has them (its
    /// `meta`): an empty object when it is empty or not one.
    pub meta: atm_common::Project,
    /// As atm resolved it. The sprints and releases with their figures are routes of their own (ATM-1256).
    pub vocabulary: VocabularyView,
    /// How big the working task data is where the store keeps it.
    pub bytes: atm_common::ByteCount,
    /// The tasks the filters keep, each with what atm derives for it: the page asked for, all without one.
    pub tasks: Vec<TaskView>,
    /// How many tasks the filters keep, before the page is cut (ATM-1220): a filter's "12 tasks match".
    pub total: ListCount,
    /// Those tasks by the kind of their status, before the page is cut (ATM-1237: a list group's "d of n done").
    pub kinds: crate::tally::KindCounts,
    /// What a tolerant read found wrong with the file.
    pub problems: Vec<String>,
    /// For the working tasks, when atm suggests archiving (CLI-5.1: they are over the threshold).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_hint: Option<ArchiveHint>,
}

impl Default for TaskSnapshot {
    fn default() -> Self {
        let meta = atm_common::Project::default();
        let vocabulary = Vocabulary::default();
        Self {
            collection: Collection::Tasks,
            features: Collection::Tasks.policy().features(),
            archive: ArchiveMode::Kept,
            vocabulary: crate::vocabulary::served(&vocabulary, &atm_common::ProjectRecord::new()),
            meta,
            bytes: atm_common::ByteCount::default(),
            tasks: Vec::new(),
            total: ListCount::default(),
            kinds: crate::tally::KindCounts::default(),
            problems: Vec::new(),
            archive_hint: None,
        }
    }
}

impl TaskSnapshot {
    /// Its tasks as a board's cards show them ([`TaskView::as_card`], ATM-1360).
    #[must_use]
    pub fn as_cards(mut self) -> Self {
        self.tasks = self.tasks.into_iter().map(TaskView::as_card).collect();
        self
    }
}

/// A snapshot as `atm task list --json --all` prints it: without its size, which only the REST API serves, and with the
/// sprints and releases, which the REST API serves on routes of their own (ATM-1256).
#[derive(Debug, Clone, Serialize)]
pub struct ListedSnapshot {
    pub meta: atm_common::Project,
    pub vocabulary: VocabularyView,
    pub sprints: SprintViews,
    pub releases: Vec<ReleaseView>,
    pub tasks: Vec<TaskView>,
    pub problems: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_hint: Option<ArchiveHint>,
}

/// The project's tasks the filters keep as `atm task list --json --all` prints them ([`ListedSnapshot`]).
///
/// # Errors
/// As [`task_snapshot`].
pub fn listed_snapshot(
    project: &Project,
    filters: &crate::query::Filters,
) -> Result<ListedSnapshot> {
    let snapshot = task_snapshot(project, filters)?;
    Ok(ListedSnapshot {
        meta: snapshot.meta,
        vocabulary: snapshot.vocabulary,
        sprints: crate::sprints::sprint_views(project)?,
        releases: crate::releases::release_views(project)?,
        tasks: snapshot.tasks,
        problems: snapshot.problems,
        archive_hint: snapshot.archive_hint,
    })
}

/// The project's tasks the filters keep, with its meta, vocabulary and size in the same snapshot.
///
/// # Errors
/// A filter naming no such sprint or release (exit code 2), task data that can't be read.
pub fn task_snapshot(project: &Project, filters: &crate::query::Filters) -> Result<TaskSnapshot> {
    let preparing = atm_common::timings::phase("snapshot: settings, vocabulary, archive");
    let data = project.data();
    let store = data.store();
    let settings = data.record(Vec::new())?;
    let meta = data.settings(&project.settings()?);
    let vocabulary = data.vocabulary()?;
    let archive = crate::archive::archive_mode(project);
    drop(preparing);
    let archive_hint = if filters.archived || archive == ArchiveMode::NotNeeded {
        None
    } else {
        atm_common::archive::archive_hint(
            &settings.with_tasks(data.tasks(&atm_db::Query::new())?),
            &vocabulary,
            store.stored_size().working,
            project.now(),
        )
    };
    let crate::query::TaskViewPage {
        tasks,
        total,
        kinds,
    } = crate::query::task_page(project, filters)?;
    let _finishing = atm_common::timings::phase("snapshot: vocabulary served, size, problems");
    Ok(TaskSnapshot {
        collection: project.collection(),
        features: project.collection().policy().features(),
        archive,
        vocabulary: crate::vocabulary::served(&vocabulary, &settings),
        meta,
        bytes: store.stored_size().working,
        tasks,
        total,
        kinds,
        problems: crate::query::read_problems(project)?,
        archive_hint,
    })
}

/// What the project's data is made of now, by part, for the REST API's `ETag`s.
#[must_use]
pub fn project_stamp(project: &Project) -> atm_db::StoreStamp {
    project.stamp()
}

#[cfg(test)]
mod tests;
