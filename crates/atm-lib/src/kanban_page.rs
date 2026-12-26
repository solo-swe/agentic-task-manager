use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use atm_common::{Collection, Kind, Result, StatusId, Vocabulary};
use serde::Serialize;

use crate::query::{Filters, TaskView};
use crate::releases::ReleaseViews;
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

const COLUMN_PAGE: u32 = 50;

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
    pub heading: ProjectHeading,
    /// One per status of the vocabulary the status filter keeps, in its order, then the others in use.
    pub columns: Vec<KanbanColumn>,
}

/// `project`'s Kanban tab for `filters` as the page's address gives them ([`ACTIVE_SPRINT`] and [`BACKLOG`] among
/// the sprints).
///
/// # Errors
/// As the routes it is made of: task data that can't be read, a filter naming no such sprint or release.
pub fn kanban_page(project: &Member, filters: &Filters) -> Result<KanbanPage> {
    let vocab = project.project()?.data().vocabulary()?;
    let filters = with_sprints_named(filters, &vocab);
    let heading = project_heading(project, &filters)?;
    let other = statuses_outside(&vocab, &heading.tally);
    let shown = column_statuses(&vocab, other, &filters.status);
    let asked = shown
        .iter()
        .map(|(statuses, kind)| column_filters(&filters, statuses, *kind))
        .collect::<Result<Vec<_>>>()?;
    let pages = {
        let _t = atm_common::timings::phase("kanban: the columns");
        project.task_pages(Collection::Tasks, &asked)?
    };
    let columns = shown
        .into_iter()
        .zip(pages)
        .map(|((statuses, _), page)| KanbanColumn {
            statuses,
            tasks: page.tasks,
            total: page.total,
            kinds: page.kinds,
        })
        .collect();
    Ok(KanbanPage { heading, columns })
}

fn project_heading(project: &Member, filters: &Filters) -> Result<ProjectHeading> {
    let timed = atm_common::timings::phase;
    let snapshot = {
        let _t = timed("kanban: the facts");
        project.tasks(Collection::Tasks, &paged(Filters::default(), None, 0)?)?
    };
    let sprints = {
        let _t = timed("kanban: the sprints");
        project.sprints()?
    };
    let releases = {
        let _t = timed("kanban: the releases");
        project.releases()?
    };
    let claims = {
        let _t = timed("kanban: the claims");
        ClaimList {
            claims: project.claims(),
        }
    };
    let sync = {
        let _t = timed("kanban: the sync");
        project.sync()?
    };
    let tally = {
        let _t = timed("kanban: the tally");
        project.tallies(Collection::Tasks, &Filters::default())?
    };
    let facets = {
        let _t = timed("kanban: the facets");
        project.tallies(Collection::Tasks, filters)?
    };
    let stats = {
        let _t = timed("kanban: the stats");
        project.stats(&StatsQuery::default())?
    };
    Ok(ProjectHeading {
        facts: snapshot,
        sprints,
        releases,
        claims,
        sync,
        tally,
        facets,
        stats,
    })
}

fn column_filters(filters: &Filters, statuses: &[StatusId], kind: Option<Kind>) -> Result<Filters> {
    let asked = Filters {
        status: statuses.iter().map(ToString::to_string).collect(),
        ..filters.clone()
    };
    paged(asked, Some(column_order(kind)), COLUMN_PAGE)
}

fn paged(filters: Filters, order: Option<TaskOrder>, size: u32) -> Result<Filters> {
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

fn with_sprints_named(filters: &Filters, vocab: &Vocabulary) -> Filters {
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

fn statuses_outside(vocab: &Vocabulary, tally: &TaskTallies) -> Vec<StatusId> {
    tally
        .working
        .values
        .status
        .iter()
        .map(|used| used.value.clone())
        .filter(|status| !vocab.statuses.iter().any(|s| &s.id == status))
        .collect()
}

fn column_statuses(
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
