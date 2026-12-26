use atm_common::search::SearchText;
use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use atm_common::{Collection, TaskId};
use atm_lib::query::Filters;
use atm_lib::workspaces::{Member, too_large};
use axum::http::HeaderMap;
use axum::response::Response;

use super::query::Query;
use super::{error_response, etag, not_modified, now_of, ok_json, stamped, unchanged};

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

pub(super) fn collection_of(query: &Query) -> atm_common::Result<Collection> {
    query
        .first("collection")
        .map_or(Ok(Collection::Tasks), Collection::named)
}

pub(super) fn get_tasks(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let collection = match collection_of(query) {
        Ok(collection) => collection,
        Err(e) => return error_response(&e),
    };
    let stamp = &project.stamp;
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
    let cards = match query.first("fields") {
        None => false,
        Some("card") => true,
        Some(other) => {
            return error_response(&atm_common::Error::Invalid(format!(
                "fields: card, or none for the whole view, not {other}"
            )));
        }
    };
    match task_filters(query).and_then(|filters| project.tasks(collection, &filters)) {
        Ok(snapshot) => {
            let snapshot = if cards { snapshot.as_cards() } else { snapshot };
            ok_json(&stamped(snapshot, now_of(project)), Some(&tag))
        }
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
