//! A project's tasks, with what atm derives for them (docs/multi-project-api.md §2.5).

use atm_lib::query::Filters;
use atm_lib::workspaces::{Member, too_large};
use axum::http::HeaderMap;
use axum::response::Response;
use serde_json::json;

use super::query::Query;
use super::{error_response, etag, not_modified, now_of, ok_json, stamped, unchanged};

/// atm-lib's filters from the route's query (docs/layered-architecture.md §6.2): the list filters repeatable, the
/// flags `true` or `1`, other parameters ignored.
fn task_filters(query: &Query) -> Filters {
    let all = |name: &str| -> Vec<String> { query.all(name).map(String::from).collect() };
    let first = |name: &str| query.first(name).map(String::from);
    let flag = |name: &str| {
        query
            .first(name)
            .is_some_and(|v| matches!(v.to_lowercase().as_str(), "true" | "1"))
    };
    Filters {
        sprint: all("sprint"),
        backlog: flag("backlog"),
        release: first("release"),
        component: first("component"),
        status: all("status"),
        type_: first("type"),
        priority: first("priority"),
        label: all("label"),
        agent: first("agent"),
        ready: flag("ready"),
        blocked: flag("blocked"),
        in_pr: flag("in_pr"),
        with_user: flag("with_user"),
        archived: flag("archived"),
    }
}

/// `GET …/projects/<p>/tasks`: the tasks the filters keep, each with its derived values, and in the same snapshot its
/// meta and how big its task data is. Read tolerantly: the dashboard shows a malformed task file, with what is wrong
/// with it (T-377). The `ETag` changes with the task data, the archive, the query, and the task data of the other
/// projects its tasks name (docs/cross-project-freshness-design.md §5.3 D): a poll sees another project's change, and
/// still gets a 304 for anything else.
pub(super) fn get_tasks(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let stamp = &project.stamp;
    // Each request reads the whole task data into memory: a runaway file is refused before anything is worked out
    if too_large(stamp)
        && let Err(e) = project.tasks(&Filters::default())
    {
        return error_response(&e);
    }
    let tag = etag(&json!([
        stamp.tasks,
        stamp.archive,
        query,
        project.others_version()
    ]));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    match project.tasks(&task_filters(query)) {
        Ok(snapshot) => ok_json(&stamped(json!(snapshot), now_of(project)), Some(&tag)),
        // As every route maps them (ATM-664): a filter naming no such sprint or release 400, an unreadable task file 500
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
