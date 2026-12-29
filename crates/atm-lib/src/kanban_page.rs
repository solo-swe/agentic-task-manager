use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use atm_common::{ChangeCursor, Collection, Kind, Result, StatusId, Vocabulary};
use serde::Serialize;

use crate::query::{Filters, TaskView};
use crate::releases::{ReleaseView, ReleaseViews};
use crate::snapshot::TaskSnapshot;
use crate::sprints::SprintViews;
use crate::stats::{ProjectStats, StatsQuery};
use crate::sync_line::SyncAnswer;
use crate::tally::{KindCounts, TaskTallies};
use crate::workspaces::{ClaimList, Member};

/// The Sprint filter's value for the active sprint, whichever it is, as the page's address writes it.
pub const ACTIVE_SPRINT: &str = ":active";
/// The Sprint filter's value for the backlog, as the page's address writes it.
pub const BACKLOG: &str = ":backlog";

pub(crate) const COLUMN_PAGE: u32 = 50;

/// What the header, the scope bar and the filters show around any of a project's tabs.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ProjectHeading {
    /// The project, its vocabulary and workflow: the tasks route's answer without tasks.
    pub facts: TaskSnapshot,
    pub sprints: SprintViews,
    pub releases: ReleaseViews,
    pub claims: ClaimList,
    pub sync: SyncAnswer,
    /// The whole project's tasks counted.
    pub tally: TaskTallies,
    /// The same, with the facets of the filters.
    pub facets: TaskTallies,
    pub stats: ProjectStats,
}

/// A status column of the board: the first page of its tasks the filters keep, in its order, with how many it holds.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct KanbanColumn {
    /// Its status; several for the column of the statuses the vocabulary doesn't name.
    pub statuses: Vec<StatusId>,
    pub tasks: Vec<TaskView>,
    pub total: ListCount,
    pub kinds: KindCounts,
}

/// The Kanban tab: everything it shows before anyone scrolls or opens something.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct KanbanPage {
    /// Where the store's data stood before the page was read: a refresh asks for what changed since.
    pub cursor: ChangeCursor,
    pub heading: ProjectHeading,
    /// One per status of the vocabulary the status filter keeps, in its order, then the others in use.
    pub columns: Vec<KanbanColumn>,
}

/// A Kanban tab asked for: its project, what its data is made of, and its filters. Two requests asking the same at
/// once get one page ([`crate::in_flight::InFlight`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KanbanAsk {
    project: atm_common::ProjectAddress,
    stamp: atm_db::StoreStamp,
    filters: Filters,
}

/// `project`'s Kanban tab for `filters` as the page's address gives them ([`ACTIVE_SPRINT`] and [`BACKLOG`] among
/// the sprints): the one another request is making of the same data now, or else one made for this one.
///
/// # Errors
/// As the routes it is made of: task data that can't be read, a filter naming no such sprint or release.
pub fn kanban_page(project: &Member, filters: &Filters) -> Result<KanbanPage> {
    let asked = KanbanAsk {
        project: project.entry.address()?,
        stamp: project.stamp.clone(),
        filters: filters.clone(),
    };
    project
        .runtime
        .kanban_pages()
        .answer(&asked, || kanban_page_now(project, filters))
}

fn kanban_page_now(project: &Member, filters: &Filters) -> Result<KanbanPage> {
    let cursor = page_cursor(project)?;
    let vocab = project.project()?.data().vocabulary()?;
    let filters = with_sprints_named(filters, &vocab);
    let named = column_statuses(&vocab, Vec::new(), &filters.status);
    let asked = named
        .iter()
        .map(|(statuses, kind)| column_filters(&filters, statuses, *kind, COLUMN_PAGE))
        .collect::<Result<Vec<_>>>()?;
    let (heading, mut columns) = std::thread::scope(|scope| -> Result<_> {
        let heading = project_heading(scope, project, &filters);
        let columns = timed(scope, "kanban: the columns", || {
            let statuses = named.into_iter().map(|(statuses, _)| statuses);
            let pages = project.task_pages(Collection::Tasks, &asked)?;
            Ok(statuses
                .zip(pages)
                .map(|(statuses, page)| column_of(statuses, page))
                .collect::<Vec<_>>())
        });
        Ok((heading.joined()?, joined(columns)?))
    })?;
    let other = statuses_outside(&vocab, &heading.tally);
    if let Some((statuses, _)) = column_statuses(&vocab, other, &filters.status)
        .into_iter()
        .find(|(_, kind)| kind.is_none())
    {
        let asked = column_filters(&filters, &statuses, None, COLUMN_PAGE)?;
        columns.push(kanban_column(project, statuses, &asked)?);
    }
    Ok(KanbanPage {
        cursor,
        heading,
        columns,
    })
}

pub(crate) fn page_cursor(project: &Member) -> Result<ChangeCursor> {
    project.project()?.store().cursor()
}

fn kanban_column(
    project: &Member,
    statuses: Vec<StatusId>,
    asked: &Filters,
) -> Result<KanbanColumn> {
    Ok(column_of(
        statuses,
        project.task_page(Collection::Tasks, asked)?,
    ))
}

pub(crate) fn column_of(statuses: Vec<StatusId>, page: crate::query::TaskViewPage) -> KanbanColumn {
    KanbanColumn {
        statuses,
        tasks: page.tasks.into_iter().map(TaskView::as_card).collect(),
        total: page.total,
        kinds: page.kinds,
    }
}

pub(crate) type Part<'s, T> = std::thread::ScopedJoinHandle<'s, Result<T>>;

pub(crate) fn timed<'s, T: Send + 's>(
    scope: &'s std::thread::Scope<'s, '_>,
    phase: &'static str,
    part: impl FnOnce() -> Result<T> + Send + 's,
) -> Part<'s, T> {
    scope.spawn(move || {
        let _t = atm_common::timings::phase(phase);
        part()
    })
}

pub(crate) fn joined<T>(part: Part<'_, T>) -> Result<T> {
    part.join()
        .unwrap_or_else(|_| Err(atm_common::Error::failed("a part of the page panicked")))
}

pub(crate) struct HeadingParts<'s> {
    facts: Part<'s, TaskSnapshot>,
    sprints: Part<'s, SprintViews>,
    releases: Part<'s, ReleaseViews>,
    sync: Part<'s, SyncAnswer>,
    tally: Part<'s, TaskTallies>,
    facets: Part<'s, TaskTallies>,
    stats: Part<'s, ProjectStats>,
    claims: ClaimList,
}

impl HeadingParts<'_> {
    pub(crate) fn joined(self) -> Result<ProjectHeading> {
        Ok(ProjectHeading {
            facts: joined(self.facts)?,
            sprints: joined(self.sprints)?,
            releases: joined(self.releases)?,
            claims: self.claims,
            sync: joined(self.sync)?,
            tally: joined(self.tally)?,
            facets: joined(self.facets)?,
            stats: joined(self.stats)?,
        })
    }
}

pub(crate) fn project_heading<'s>(
    scope: &'s std::thread::Scope<'s, '_>,
    project: &'s Member,
    filters: &'s Filters,
) -> HeadingParts<'s> {
    HeadingParts {
        facts: timed(scope, "kanban: the facts", || {
            project.tasks(Collection::Tasks, &paged(Filters::default(), None, 0)?)
        }),
        sprints: timed(scope, "kanban: the sprints", || project.sprints()),
        releases: timed(scope, "kanban: the releases", || release_figures(project)),
        sync: timed(scope, "kanban: the sync", || project.sync()),
        tally: timed(scope, "kanban: the tally", || {
            project.tallies(Collection::Tasks, &Filters::default())
        }),
        facets: timed(scope, "kanban: the facets", || {
            project.tallies(Collection::Tasks, filters)
        }),
        stats: timed(scope, "kanban: the stats", || {
            project
                .stats(&StatsQuery::default())
                .map(ProjectStats::without_histogram)
        }),
        claims: ClaimList {
            claims: project.claims(),
        },
    }
}

pub(crate) fn release_figures(project: &Member) -> Result<ReleaseViews> {
    project.releases().map(|views| ReleaseViews {
        releases: views
            .releases
            .into_iter()
            .map(ReleaseView::figures)
            .collect(),
    })
}

pub(crate) fn column_filters(
    filters: &Filters,
    statuses: &[StatusId],
    kind: Option<Kind>,
    size: u32,
) -> Result<Filters> {
    let asked = Filters {
        status: statuses.iter().map(ToString::to_string).collect(),
        ..filters.clone()
    };
    paged(asked, Some(column_order(kind)), size)
}

pub(crate) fn paged(filters: Filters, order: Option<TaskOrder>, size: u32) -> Result<Filters> {
    Ok(Filters {
        page: TaskPage {
            order,
            start: ListCount::default(),
            size: Some(PageSize::new(size)?),
        },
        ..filters
    })
}

fn column_order(kind: Option<Kind>) -> TaskOrder {
    match kind {
        Some(Kind::Todo) => TaskOrder::ReadyFirst,
        Some(Kind::Active) => TaskOrder::RecentlyStarted,
        Some(Kind::Done) => TaskOrder::RecentlyCompleted,
        _ => TaskOrder::Phase,
    }
}

pub(crate) fn with_sprints_named(filters: &Filters, vocab: &Vocabulary) -> Filters {
    let active = vocab.active_sprint().map(|s| s.id().to_string());
    Filters {
        backlog: filters.backlog || filters.sprint.iter().any(|s| s == BACKLOG),
        sprint: filters
            .sprint
            .iter()
            .filter(|s| *s != BACKLOG)
            .filter_map(|s| {
                if s == ACTIVE_SPRINT {
                    active.clone()
                } else {
                    Some(s.clone())
                }
            })
            .collect(),
        ..filters.clone()
    }
}

pub(crate) fn statuses_outside(vocab: &Vocabulary, tally: &TaskTallies) -> Vec<StatusId> {
    tally
        .working
        .values
        .status
        .iter()
        .map(|used| used.value.clone())
        .filter(|status| !vocab.statuses.iter().any(|s| &s.id == status))
        .collect()
}

pub(crate) fn column_statuses(
    vocab: &Vocabulary,
    other: Vec<StatusId>,
    kept: &[String],
) -> Vec<(Vec<StatusId>, Option<Kind>)> {
    let keeps = |status: &StatusId| kept.is_empty() || kept.iter().any(|k| k == status.as_str());
    let named = vocab
        .statuses
        .iter()
        .filter(|s| keeps(&s.id))
        .map(|s| (vec![s.id.clone()], Some(s.kind)));
    let other: Vec<StatusId> = other.into_iter().filter(keeps).collect();
    named
        .chain((!other.is_empty()).then_some((other, None)))
        .collect()
}

#[cfg(test)]
mod tests;
