use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Collection, Result};
use serde::Serialize;

use crate::kanban_page::{
    BACKLOG, ProjectHeading, joined, page_cursor, paged, project_heading, timed, with_sprints_named,
};
use crate::query::{Filters, NO_VALUE, TaskView};
use crate::tally::{Facet, FilterFacets, KindCounts};
use crate::workspaces::Member;

pub(crate) const GROUP_PAGE: u32 = 50;

/// The key of the List's one group when it isn't grouped.
pub const WHOLE_LIST: &str = "all";

/// What the List groups its tasks by, as the page's address names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListGrouping {
    Sprint,
    Label,
    Component,
    None,
}

impl ListGrouping {
    /// The grouping the address names `by`.
    ///
    /// # Errors
    /// `Invalid` for a name that is none of `sprint`, `label`, `component` and `none`.
    pub fn named(by: &str) -> Result<Self> {
        match by {
            "sprint" => Ok(Self::Sprint),
            "label" => Ok(Self::Label),
            "component" => Ok(Self::Component),
            "none" => Ok(Self::None),
            _ => Err(atm_common::Error::Invalid(format!(
                "no such grouping: {by} (sprint, label, component, none)"
            ))),
        }
    }
}

/// A group of the List: the first page of the tasks the filters keep with its value, as its rows show them, with how
/// many it holds.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ListGroup {
    /// Its value: a sprint's ID or the backlog's, a label or a component, the value of the tasks with none, or the
    /// whole list's.
    pub key: String,
    pub tasks: Vec<TaskView>,
    pub total: ListCount,
    pub kinds: KindCounts,
}

/// The List tab: everything it shows before anyone scrolls or opens something.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ListPage {
    /// Where the store's data stood before the page was read: a refresh asks for what changed since.
    pub cursor: ChangeCursor,
    pub heading: ProjectHeading,
    /// One per value of the grouping the filters keep tasks with, those the grouping's own filter names only.
    pub groups: Vec<ListGroup>,
}

/// `project`'s List tab for `filters` as the page's address gives them, grouped `by`: of its groups, those `asked`
/// names (by their keys), every one when it names none.
///
/// # Errors
/// As the routes it is made of: task data that can't be read, a filter naming no such sprint or release.
pub fn list_page(
    project: &Member,
    filters: &Filters,
    by: ListGrouping,
    asked: &[String],
) -> Result<ListPage> {
    let cursor = page_cursor(project)?;
    let vocab = project.project()?.data().vocabulary()?;
    let filters = with_sprints_named(filters, &vocab);
    let heading = std::thread::scope(|scope| project_heading(scope, project, &filters).joined())?;
    let keys = group_keys(&heading.facets.working.facets, &filters, by)
        .into_iter()
        .filter(|key| asked.is_empty() || asked.contains(key));
    let groups = list_groups(project, &filters, by, keys.map(|key| (key, GROUP_PAGE)))?
        .into_iter()
        .map(|(key, page)| ListGroup {
            key,
            tasks: page.tasks.into_iter().map(TaskView::as_row).collect(),
            total: page.total,
            kinds: page.kinds,
        })
        .collect();
    Ok(ListPage {
        cursor,
        heading,
        groups,
    })
}

pub(crate) fn list_groups(
    project: &Member,
    filters: &Filters,
    by: ListGrouping,
    keys: impl Iterator<Item = (String, u32)>,
) -> Result<Vec<(String, crate::query::TaskViewPage)>> {
    std::thread::scope(|scope| {
        let parts = keys
            .map(|(key, size)| {
                let asked = paged(group_filters(filters, by, &key), filters.page.order, size)?;
                Ok(timed(scope, "list: a group", move || {
                    Ok((key, project.task_page(Collection::Tasks, &asked)?))
                }))
            })
            .collect::<Result<Vec<_>>>()?;
        parts.into_iter().map(joined).collect()
    })
}

pub(crate) fn group_keys(
    facets: &FilterFacets,
    filters: &Filters,
    by: ListGrouping,
) -> Vec<String> {
    let (values, none, selected): (Vec<String>, String, Vec<String>) = match by {
        ListGrouping::None => return vec![WHOLE_LIST.to_owned()],
        ListGrouping::Sprint => (
            used(&facets.sprint),
            BACKLOG.to_owned(),
            filters
                .sprint
                .iter()
                .cloned()
                .chain(filters.backlog.then(|| BACKLOG.to_owned()))
                .collect(),
        ),
        ListGrouping::Label => (
            used(&facets.label),
            NO_VALUE.to_owned(),
            filters.label.clone(),
        ),
        ListGrouping::Component => (
            used(&facets.component),
            NO_VALUE.to_owned(),
            filters.component.clone(),
        ),
    };
    let with_none = facet_none(facets, by) > ListCount::default();
    values
        .into_iter()
        .chain(with_none.then_some(none))
        .filter(|key| selected.is_empty() || selected.contains(key))
        .collect()
}

fn used<T: ToString>(facet: &Facet<T>) -> Vec<String> {
    facet
        .values
        .iter()
        .filter(|v| v.tasks > ListCount::default())
        .map(|v| v.value.to_string())
        .collect()
}

fn facet_none(facets: &FilterFacets, by: ListGrouping) -> ListCount {
    match by {
        ListGrouping::Sprint => facets.sprint.none,
        ListGrouping::Label => facets.label.none,
        ListGrouping::Component => facets.component.none,
        ListGrouping::None => ListCount::default(),
    }
}

pub(crate) fn group_filters(filters: &Filters, by: ListGrouping, key: &str) -> Filters {
    let only = vec![key.to_owned()];
    match by {
        ListGrouping::None => filters.clone(),
        ListGrouping::Sprint if key == BACKLOG => Filters {
            sprint: Vec::new(),
            backlog: true,
            ..filters.clone()
        },
        ListGrouping::Sprint => Filters {
            sprint: only,
            backlog: false,
            ..filters.clone()
        },
        ListGrouping::Label => Filters {
            label: only,
            ..filters.clone()
        },
        ListGrouping::Component => Filters {
            component: only,
            ..filters.clone()
        },
    }
}

#[cfg(test)]
mod tests;
