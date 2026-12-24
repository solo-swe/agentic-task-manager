//! The project's task data as the REST API and `atm task list --json --all` serve it, in one snapshot, and the stamp
//! its `ETag`s are made from.

use atm_common::archive::{ArchiveHint, ArchiveMode};
use atm_common::collection::Feature;
use atm_common::task_page::ListCount;
use atm_common::vocabulary::Vocabulary;
use atm_common::{Collection, ProjectInfo, Result};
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
    pub meta: ProjectInfo,
    /// As atm resolved it.
    pub vocabulary: VocabularyView,
    /// With their figures.
    pub sprints: SprintViews,
    /// With their figures.
    pub releases: Vec<ReleaseView>,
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
    /// An empty project's: no meta, the default vocabulary, nothing else.
    fn default() -> Self {
        let meta = ProjectInfo::default();
        let vocabulary = Vocabulary::default();
        Self {
            collection: Collection::Tasks,
            features: Collection::Tasks.policy().features(),
            archive: ArchiveMode::Kept,
            vocabulary: crate::vocabulary::served(&vocabulary, &meta),
            meta,
            sprints: SprintViews {
                sprints: Vec::new(),
                backlog: 0,
                from_phases: false,
            },
            releases: Vec::new(),
            bytes: atm_common::ByteCount::default(),
            tasks: Vec::new(),
            total: ListCount::default(),
            kinds: crate::tally::KindCounts::default(),
            problems: Vec::new(),
            archive_hint: None,
        }
    }
}

/// A snapshot as `atm task list --json --all` prints it: without its size, which only the REST API serves.
#[derive(Debug, Clone, Serialize)]
pub struct ListedSnapshot<'a> {
    pub meta: &'a ProjectInfo,
    pub vocabulary: &'a VocabularyView,
    pub sprints: &'a SprintViews,
    pub releases: &'a [ReleaseView],
    pub tasks: &'a [TaskView],
    pub problems: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_hint: Option<&'a ArchiveHint>,
}

impl TaskSnapshot {
    /// The snapshot without its size ([`ListedSnapshot`]).
    #[must_use]
    pub fn listed(&self) -> ListedSnapshot<'_> {
        ListedSnapshot {
            meta: &self.meta,
            vocabulary: &self.vocabulary,
            sprints: &self.sprints,
            releases: &self.releases,
            tasks: &self.tasks,
            problems: &self.problems,
            archive_hint: self.archive_hint.as_ref(),
        }
    }
}

/// The project's tasks the filters keep, with its meta, vocabulary, sprints, releases and size in the same snapshot.
///
/// # Errors
/// A filter naming no such sprint or release (exit code 2), task data that can't be read.
pub fn task_snapshot(project: &Project, filters: &crate::query::Filters) -> Result<TaskSnapshot> {
    let store = project.store();
    let meta = store.record()?.info().clone();
    let archive = crate::archive::archive_mode(project);
    // Never for a project that needs no archive (ATM-1083)
    let archive_hint = if filters.archived || archive == ArchiveMode::NotNeeded {
        None
    } else {
        atm_common::archive::archive_hint(
            store.record()?,
            store.vocabulary()?,
            store.stored_size().working,
            project.now(),
        )
    };
    let crate::query::TaskViewPage {
        tasks,
        total,
        kinds,
    } = crate::query::task_page(project, filters)?;
    Ok(TaskSnapshot {
        collection: project.collection(),
        features: project.collection().policy().features(),
        archive,
        vocabulary: crate::vocabulary::served(store.vocabulary()?, &meta),
        meta,
        sprints: crate::sprints::sprint_views(project)?,
        releases: crate::releases::release_views(project)?,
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
