//! A project's tasks, with what atm derives for them (docs/multi-project-api.md §2.5).

use atm_common::search::SearchText;
use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use atm_common::{Collection, TaskId};
use atm_lib::query::Filters;
use atm_lib::workspaces::{Member, too_large};
use axum::http::HeaderMap;
use axum::response::Response;

use super::query::Query;
use super::{error_response, etag, not_modified, now_of, ok_json, stamped, unchanged};

/// atm-lib's filters from the route's query (docs/layered-architecture.md §6.2): every list filter repeatable, as the
/// page writes them (ATM-1234: `release`, `component`, `type`, `priority`, `stage` and `agent` as `sprint`, `status`
/// and `label` were; one value is a list of one), the flags `true` or `1`, `only` the tasks of these IDs (ATM-1235: a
/// key typed whole in the search box), `search` a search as `atm task list --search` takes it (ATM-1214; empty: none), the page
/// (ATM-1220) `sort` (`key`, `recently_updated`, `recently_created`), `offset` and `limit`, other parameters ignored.
///
/// # Errors
/// `Invalid` for a search that isn't one, an order atm doesn't know, an offset that isn't a count, a limit out of
/// 1 to 1,000.
pub(super) fn task_filters(query: &Query) -> atm_common::Result<Filters> {
    let all = |name: &str| -> Vec<String> { query.all(name).map(String::from).collect() };
    let flag = |name: &str| {
        query
            .first(name)
            .is_some_and(|v| matches!(v.to_lowercase().as_str(), "true" | "1"))
    };
    let search = query
        .first("search")
        .filter(|text| !text.trim().is_empty())
        .map(SearchText::parse)
        .transpose()?;
    Ok(Filters {
        sprint: all("sprint"),
        backlog: flag("backlog"),
        release: all("release"),
        component: all("component"),
        status: all("status"),
        type_: all("type"),
        priority: all("priority"),
        stage: all("stage"),
        label: all("label"),
        agent: all("agent"),
        ready: flag("ready"),
        blocked: flag("blocked"),
        in_pr: flag("in_pr"),
        with_user: flag("with_user"),
        question_for_you: flag("question_for_you"),
        archived: flag("archived"),
        only: query
            .all("only")
            .filter(|id| !id.is_empty())
            .map(TaskId::parse)
            .collect::<atm_common::Result<_>>()?,
        search,
        page: TaskPage {
            order: query.first("sort").map(TaskOrder::named).transpose()?,
            start: query
                .first("offset")
                .map(ListCount::parse)
                .transpose()?
                .unwrap_or_default(),
            size: query.first("limit").map(PageSize::parse).transpose()?,
        },
    })
}

/// The collection `?collection=` names (ADR-019): the tasks without one.
///
/// # Errors
/// `Invalid` for a collection atm doesn't know.
pub(super) fn collection_of(query: &Query) -> atm_common::Result<Collection> {
    query
        .first("collection")
        .map_or(Ok(Collection::Tasks), Collection::named)
}

/// `GET …/projects/<p>/tasks`: the tasks of the collection `?collection=` names (the tasks, or the inbox's items:
/// ADR-019) the filters keep, each with its derived values, and in the same snapshot its meta and how big its task
/// data is. Read tolerantly: the dashboard shows a malformed task file, with what is wrong with it (T-377). The `ETag`
/// changes with the task data, the archive, the inbox (an item's tasks are the tasks naming it), the query, and the
/// working copies a task is shown from (ATM-1242), the
/// task data of the other projects its tasks name (docs/cross-project-freshness-design.md §5.3 D): a poll sees another
/// project's change, and still gets a 304 for anything else.
pub(super) fn get_tasks(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let collection = match collection_of(query) {
        Ok(collection) => collection,
        Err(e) => return error_response(&e),
    };
    let stamp = &project.stamp;
    // Each request reads the whole task data into memory: a runaway file is refused before anything is worked out
    if too_large(stamp)
        && let Err(e) = project.tasks(collection, &Filters::default())
    {
        return error_response(&e);
    }
    let tag = etag(&(
        &stamp.tasks,
        &stamp.archive,
        &stamp.inbox,
        query,
        project.others_version(),
        project.copies_version(),
    ));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    match task_filters(query).and_then(|filters| project.tasks(collection, &filters)) {
        Ok(snapshot) => ok_json(&stamped(snapshot, now_of(project)), Some(&tag)),
        // As every route maps them (ATM-664): a filter naming no such sprint or release 400, an unreadable task file 500
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
