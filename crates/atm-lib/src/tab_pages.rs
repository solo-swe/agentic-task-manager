use atm_common::{ChangeCursor, Result};
use serde::Serialize;

use crate::kanban_page::{
    ProjectHeading, joined, page_cursor, project_heading, timed, with_sprints_named,
};
use crate::query::Filters;
use crate::task_graph::TaskGraph;
use crate::task_history::TaskHistory;
use crate::workspaces::Member;

/// The Graph tab: the heading and the graph it draws.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct GraphPage {
    /// Where the store's data stood before the page was read: a refresh asks for what changed since.
    pub cursor: ChangeCursor,
    pub heading: ProjectHeading,
    pub graph: TaskGraph,
}

/// The Progress tab: the heading and the history its charts read.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ProgressPage {
    /// Where the store's data stood before the page was read: a refresh asks for what changed since.
    pub cursor: ChangeCursor,
    /// Its releases with their notes, which the other tabs' headings leave out.
    pub heading: ProjectHeading,
    pub history: TaskHistory,
}

/// `project`'s Graph tab for `filters` as the page's address gives them.
///
/// # Errors
/// As the routes it is made of: task data that can't be read, a filter naming no such sprint or release.
pub fn graph_page(project: &Member, filters: &Filters) -> Result<GraphPage> {
    let cursor = page_cursor(project)?;
    let filters = named(project, filters)?;
    std::thread::scope(|scope| {
        let heading = project_heading(scope, project, &filters);
        let graph = timed(scope, "graph: the graph", || project.graph());
        Ok(GraphPage {
            cursor,
            heading: heading.joined()?,
            graph: joined(graph)?,
        })
    })
}

/// `project`'s Progress tab for `filters` as the page's address gives them.
///
/// # Errors
/// As the routes it is made of: task data that can't be read, a filter naming no such sprint or release.
pub fn progress_page(project: &Member, filters: &Filters) -> Result<ProgressPage> {
    let cursor = page_cursor(project)?;
    let filters = named(project, filters)?;
    std::thread::scope(|scope| {
        let heading = project_heading(scope, project, &filters);
        let history = timed(scope, "progress: the history", || project.history());
        let releases = timed(scope, "progress: the release notes", || project.releases());
        let mut heading = heading.joined()?;
        heading.releases = joined(releases)?;
        Ok(ProgressPage {
            cursor,
            heading,
            history: joined(history)?,
        })
    })
}

pub(crate) fn named(project: &Member, filters: &Filters) -> Result<Filters> {
    let vocab = project.project()?.data().vocabulary()?;
    Ok(with_sprints_named(filters, &vocab))
}

#[cfg(test)]
mod tests;
