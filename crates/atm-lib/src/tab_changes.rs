use std::collections::HashSet;

use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Collection, Result, StatusId, Task, TaskId};
use atm_db::{Change, Dao};
use serde::Serialize;

use crate::kanban_page::{
    BACKLOG, COLUMN_PAGE, KanbanPage, column_filters, column_statuses, joined, kanban_page,
    release_figures, statuses_outside, timed, with_sprints_named,
};
use crate::list_page::{
    GROUP_PAGE, ListGrouping, ListPage, WHOLE_LIST, group_keys, list_groups, list_page,
};
use crate::query::{Filters, NO_VALUE, TaskView};
use crate::releases::ReleaseViews;
use crate::sprints::SprintViews;
use crate::stats::{ProjectStats, StatsQuery};
use crate::sync_line::SyncAnswer;
use crate::tab_pages::{GraphPage, ProgressPage, graph_page, named, progress_page};
use crate::tally::{KindCounts, TaskTallies};
use crate::task_graph::GraphNode;
use crate::task_history::HistoryNode;
use crate::workspaces::{ClaimList, Member};

/// What a tab's heading shows that changed since its page's cursor.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct HeadingChanges {
    /// Always: they change outside the store's data.
    pub claims: ClaimList,
    pub sync: SyncAnswer,
    /// Counted again when a task changed, none when none did.
    pub tally: Option<TaskTallies>,
    pub facets: Option<TaskTallies>,
    pub stats: Option<ProjectStats>,
    /// Read again when a task, a sprint or a release changed.
    pub sprints: Option<SprintViews>,
    pub releases: Option<ReleaseViews>,
    /// The tasks made, changed or removed since: the page drops each where it shows it, but where this answer gives it.
    pub changed: Vec<TaskId>,
}

/// A status column's counts, and its first page when a changed task is in it now.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ColumnChanges {
    pub statuses: Vec<StatusId>,
    /// None: the page keeps the cards it shows, but the changed tasks.
    pub tasks: Option<Vec<TaskView>>,
    pub total: ListCount,
    pub kinds: KindCounts,
}

/// The Kanban tab's changes since its page's cursor.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct KanbanChanges {
    pub cursor: ChangeCursor,
    pub heading: HeadingChanges,
    /// Every column, in its order, when a task changed; none when none did.
    pub columns: Vec<ColumnChanges>,
}

/// A refresh of the Kanban tab: the whole page when the store can't say what changed, or its settings did.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum KanbanRefresh {
    Page(Box<KanbanPage>),
    Changes(Box<KanbanChanges>),
}

/// A group of the List: its counts, and its first page when a changed task is in it now.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct GroupChanges {
    pub key: String,
    /// None: the page keeps the rows it shows, but the changed tasks.
    pub tasks: Option<Vec<TaskView>>,
    pub total: ListCount,
    pub kinds: KindCounts,
}

/// The List tab's changes since its page's cursor.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ListChanges {
    pub cursor: ChangeCursor,
    pub heading: HeadingChanges,
    /// Every group, in its order, when a task changed; none when none did.
    pub groups: Vec<GroupChanges>,
}

/// A refresh of the List tab: the whole page when the store can't say what changed, or its settings did.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum ListRefresh {
    Page(Box<ListPage>),
    Changes(Box<ListChanges>),
}

/// The Graph tab's changes since its page's cursor: the changed tasks' nodes, put in place of those with their IDs.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct GraphChanges {
    pub cursor: ChangeCursor,
    pub heading: HeadingChanges,
    pub working: Vec<GraphNode>,
    pub archived: Vec<GraphNode>,
    /// The changed tasks it holds no more.
    pub removed: Vec<TaskId>,
}

/// A refresh of the Graph tab: the whole page when the store can't say what changed, or its settings did.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum GraphRefresh {
    Page(Box<GraphPage>),
    Changes(Box<GraphChanges>),
}

/// The Progress tab's changes since its page's cursor: the changed tasks' nodes, put in place of those with their IDs.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ProgressChanges {
    pub cursor: ChangeCursor,
    pub heading: HeadingChanges,
    pub working: Vec<HistoryNode>,
    pub archived: Vec<HistoryNode>,
    /// The changed tasks it holds no more.
    pub removed: Vec<TaskId>,
}

/// A refresh of the Progress tab: the whole page when the store can't say what changed, or its settings did.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum ProgressRefresh {
    Page(Box<ProgressPage>),
    Changes(Box<ProgressChanges>),
}

struct StoreChanges {
    cursor: ChangeCursor,
    kept: Vec<Task>,
    changed: Vec<TaskId>,
    plan: bool,
}

impl StoreChanges {
    fn tasks(&self) -> bool {
        !self.changed.is_empty()
    }
}

fn changes_since(project: &Member, since: &ChangeCursor) -> Result<Option<StoreChanges>> {
    let held = project.project()?;
    let cursor = held.store().cursor()?;
    let view = held.view();
    if !view.project_dao()?.changes(since)?.changes.is_empty() {
        return Ok(None);
    }
    let sprints = view.sprint_dao()?.changes(since)?.changes;
    let releases = view.release_dao()?.changes(since)?.changes;
    let told = view.task_dao()?.changes(since)?.changes;
    if any_reset(&sprints) || any_reset(&releases) || any_reset(&told) {
        return Ok(None);
    }
    let mut kept = Vec::new();
    let mut changed = Vec::new();
    for change in told {
        match change {
            Change::Kept(task) => {
                changed.extend(task.id().cloned());
                kept.push(task);
            }
            Change::Removed(id) => changed.push(id),
            Change::Reset => {}
        }
    }
    let mut seen = HashSet::new();
    changed.retain(|id| seen.insert(id.clone()));
    Ok(Some(StoreChanges {
        cursor,
        kept,
        changed,
        plan: !sprints.is_empty() || !releases.is_empty(),
    }))
}

fn any_reset<T, Id>(changes: &[Change<T, Id>]) -> bool {
    changes.iter().any(|c| matches!(c, Change::Reset))
}

fn heading_changes(
    project: &Member,
    filters: &Filters,
    changes: &StoreChanges,
    with_notes: bool,
) -> Result<HeadingChanges> {
    let tasks = changes.tasks();
    let plan = tasks || changes.plan;
    std::thread::scope(|scope| {
        let sync = timed(scope, "refresh: the sync", || project.sync());
        let tally = tasks.then(|| {
            timed(scope, "refresh: the tally", || {
                project.tallies(Collection::Tasks, &Filters::default())
            })
        });
        let facets = tasks.then(|| {
            timed(scope, "refresh: the facets", || {
                project.tallies(Collection::Tasks, filters)
            })
        });
        let stats = tasks.then(|| {
            timed(scope, "refresh: the stats", || {
                project
                    .stats(&StatsQuery::default())
                    .map(ProjectStats::without_histogram)
            })
        });
        let sprints = plan.then(|| timed(scope, "refresh: the sprints", || project.sprints()));
        let releases = plan.then(|| {
            timed(scope, "refresh: the releases", move || {
                if with_notes {
                    project.releases()
                } else {
                    release_figures(project)
                }
            })
        });
        Ok(HeadingChanges {
            claims: ClaimList {
                claims: project.claims(),
            },
            sync: joined(sync)?,
            tally: tally.map(joined).transpose()?,
            facets: facets.map(joined).transpose()?,
            stats: stats.map(joined).transpose()?,
            sprints: sprints.map(joined).transpose()?,
            releases: releases.map(joined).transpose()?,
            changed: changes.changed.clone(),
        })
    })
}

/// `project`'s Kanban tab for `filters` since the page's `cursor`: only what changed, or the whole page when the store
/// can't say (a cursor of another store among them) or the project's settings changed.
///
/// # Errors
/// As [`kanban_page`].
pub fn kanban_refresh(
    project: &Member,
    filters: &Filters,
    since: &ChangeCursor,
) -> Result<KanbanRefresh> {
    let Some(changes) = changes_since(project, since)? else {
        return Ok(KanbanRefresh::Page(Box::new(kanban_page(
            project, filters,
        )?)));
    };
    let vocab = project.project()?.data().vocabulary()?;
    let filters = with_sprints_named(filters, &vocab);
    let heading = heading_changes(project, &filters, &changes, false)?;
    let columns = match &heading.tally {
        None => Vec::new(),
        Some(tally) => {
            let moved: HashSet<&StatusId> = changes.kept.iter().filter_map(Task::status).collect();
            let shown = column_statuses(&vocab, statuses_outside(&vocab, tally), &filters.status);
            let fresh: Vec<bool> = shown
                .iter()
                .map(|(statuses, _)| statuses.iter().any(|s| moved.contains(s)))
                .collect();
            let asked = shown
                .iter()
                .zip(&fresh)
                .map(|((statuses, kind), fresh)| {
                    let size = if *fresh { COLUMN_PAGE } else { 0 };
                    column_filters(&filters, statuses, *kind, size)
                })
                .collect::<Result<Vec<_>>>()?;
            let pages = project.task_pages(Collection::Tasks, &asked)?;
            shown
                .into_iter()
                .zip(fresh)
                .zip(pages)
                .map(|(((statuses, _), fresh), page)| ColumnChanges {
                    statuses,
                    tasks: fresh.then(|| page.tasks.into_iter().map(TaskView::as_card).collect()),
                    total: page.total,
                    kinds: page.kinds,
                })
                .collect()
        }
    };
    Ok(KanbanRefresh::Changes(Box::new(KanbanChanges {
        cursor: changes.cursor,
        heading,
        columns,
    })))
}

/// `project`'s List tab for `filters`, grouped `by`, of the groups `asked` names (every one when it names none), since
/// the page's `cursor`: only what changed, or the whole page as [`kanban_refresh`] says.
///
/// # Errors
/// As [`list_page`].
pub fn list_refresh(
    project: &Member,
    filters: &Filters,
    by: ListGrouping,
    asked: &[String],
    since: &ChangeCursor,
) -> Result<ListRefresh> {
    let Some(changes) = changes_since(project, since)? else {
        return Ok(ListRefresh::Page(Box::new(list_page(
            project, filters, by, asked,
        )?)));
    };
    let vocab = project.project()?.data().vocabulary()?;
    let filters = with_sprints_named(filters, &vocab);
    let heading = heading_changes(project, &filters, &changes, false)?;
    let groups = match &heading.facets {
        None => Vec::new(),
        Some(facets) => {
            let moved: HashSet<String> = changes
                .kept
                .iter()
                .flat_map(|task| keys_of(task, by))
                .collect();
            let keys = group_keys(&facets.working.facets, &filters, by)
                .into_iter()
                .filter(|key| asked.is_empty() || asked.contains(key))
                .map(|key| {
                    let size = if moved.contains(&key) { GROUP_PAGE } else { 0 };
                    (key, size)
                })
                .collect::<Vec<_>>();
            let fresh: Vec<bool> = keys.iter().map(|(_, size)| *size > 0).collect();
            list_groups(project, &filters, by, keys.into_iter())?
                .into_iter()
                .zip(fresh)
                .map(|((key, page), fresh)| GroupChanges {
                    key,
                    tasks: fresh.then(|| page.tasks.into_iter().map(TaskView::as_row).collect()),
                    total: page.total,
                    kinds: page.kinds,
                })
                .collect()
        }
    };
    Ok(ListRefresh::Changes(Box::new(ListChanges {
        cursor: changes.cursor,
        heading,
        groups,
    })))
}

fn keys_of(task: &Task, by: ListGrouping) -> Vec<String> {
    let or_none = |keys: Vec<String>| {
        if keys.is_empty() {
            vec![NO_VALUE.to_owned()]
        } else {
            keys
        }
    };
    match by {
        ListGrouping::None => vec![WHOLE_LIST.to_owned()],
        ListGrouping::Sprint => vec![
            task.sprint()
                .map_or_else(|| BACKLOG.to_owned(), ToString::to_string),
        ],
        ListGrouping::Label => or_none(task.labels().map(ToString::to_string).collect()),
        ListGrouping::Component => or_none(task.components().map(ToString::to_string).collect()),
    }
}

/// `project`'s Graph tab for `filters` since the page's `cursor`: only what changed, or the whole page as
/// [`kanban_refresh`] says.
///
/// # Errors
/// As [`graph_page`].
pub fn graph_refresh(
    project: &Member,
    filters: &Filters,
    since: &ChangeCursor,
) -> Result<GraphRefresh> {
    let Some(changes) = changes_since(project, since)? else {
        return Ok(GraphRefresh::Page(Box::new(graph_page(project, filters)?)));
    };
    let filters = named(project, filters)?;
    let heading = heading_changes(project, &filters, &changes, false)?;
    let (working, archived, removed) = if changes.tasks() {
        let graph = project.graph()?;
        nodes_of(&changes.changed, graph.working, graph.archived, |n| &n.id)
    } else {
        Default::default()
    };
    Ok(GraphRefresh::Changes(Box::new(GraphChanges {
        cursor: changes.cursor,
        heading,
        working,
        archived,
        removed,
    })))
}

/// `project`'s Progress tab for `filters` since the page's `cursor`: only what changed, or the whole page as
/// [`kanban_refresh`] says.
///
/// # Errors
/// As [`progress_page`].
pub fn progress_refresh(
    project: &Member,
    filters: &Filters,
    since: &ChangeCursor,
) -> Result<ProgressRefresh> {
    let Some(changes) = changes_since(project, since)? else {
        return Ok(ProgressRefresh::Page(Box::new(progress_page(
            project, filters,
        )?)));
    };
    let filters = named(project, filters)?;
    let heading = heading_changes(project, &filters, &changes, true)?;
    let (working, archived, removed) = if changes.tasks() {
        let history = project.history()?;
        nodes_of(&changes.changed, history.working, history.archived, |n| {
            &n.node.id
        })
    } else {
        Default::default()
    };
    Ok(ProgressRefresh::Changes(Box::new(ProgressChanges {
        cursor: changes.cursor,
        heading,
        working,
        archived,
        removed,
    })))
}

fn nodes_of<N>(
    changed: &[TaskId],
    working: Vec<N>,
    archived: Vec<N>,
    id: impl Fn(&N) -> &TaskId,
) -> (Vec<N>, Vec<N>, Vec<TaskId>) {
    let asked: HashSet<&TaskId> = changed.iter().collect();
    let working: Vec<N> = working
        .into_iter()
        .filter(|n| asked.contains(id(n)))
        .collect();
    let archived: Vec<N> = archived
        .into_iter()
        .filter(|n| asked.contains(id(n)))
        .collect();
    let held: HashSet<&TaskId> = working.iter().chain(&archived).map(&id).collect();
    let removed = changed
        .iter()
        .filter(|changed| !held.contains(changed))
        .cloned()
        .collect();
    (working, archived, removed)
}

#[cfg(test)]
mod tests;
