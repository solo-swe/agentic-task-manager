use atm_common::Instant;
use atm_lib::Project;
use atm_lib::review_drafts;
use atm_lib::review_pages::{self, ReviewChange, ReviewQuery};
use atm_lib::review_requests::{
    self, CommentAnswer, DraftRemoval, PokeAnswer, ReviewAnswer, ReviewDrafts,
};
use atm_lib::reviews::{CommentId, ReviewHeader, ReviewRef};
use atm_lib::workspaces::{Member, project_id, workspace_id};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;
use serde::Serialize;

use super::query::Query;
use super::{
    JsonObject, Projects, RequestBody, error_response, etag, not_modified, now_in, now_of, ok_json,
    stamped, unchanged,
};
use crate::{send, send_error};

pub(super) fn get_reviews(project: &Member, query: &Query) -> Response {
    let first = |name: &str| query.first(name).map(String::from);
    let wanted = ReviewQuery {
        q: query.parameter("q").to_string(),
        status: query.all("status").map(String::from).collect(),
        author: first("author"),
        reviewer: first("reviewer"),
        task: first("task"),
        branch: first("branch"),
    };
    match project.reviews(&wanted) {
        Ok(listed) => ok_json(&stamped(listed, now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

fn round_number(query: &Query, name: &str) -> Result<Option<u32>, String> {
    let Some(given) = query.first(name) else {
        return Ok(None);
    };
    given
        .parse::<u32>()
        .ok()
        .filter(|n| *n > 0)
        .map(Some)
        .ok_or_else(|| format!("{name} is a round's number, from 1"))
}

pub(super) fn get_review(
    project: &Member,
    review: &ReviewRef,
    query: &Query,
    request: &HeaderMap,
) -> Response {
    let (round, against) = match (round_number(query, "round"), round_number(query, "against")) {
        (Ok(round), Ok(against)) => (round, against),
        (Err(why), _) | (_, Err(why)) => return send_error(StatusCode::BAD_REQUEST, &why),
    };
    let tag = match project.live_review_stamp(review, round, against) {
        Ok(stamp) => stamp.map(|s| etag(&s)),
        Err(e) => return error_response(&e),
    };
    if let Some(tag) = &tag
        && unchanged(request, tag)
    {
        return not_modified(tag, &[]);
    }
    match project.review(review, round, against) {
        Ok(page) => ok_json(&stamped(page, now_of(project)), tag.as_deref()),
        Err(e) => error_response(&e),
    }
}

pub(super) fn get_review_files(project: &Member, review: &ReviewRef, query: &Query) -> Response {
    let (round, against) = match (round_number(query, "round"), round_number(query, "against")) {
        (Ok(round), Ok(against)) => (round, against),
        (Err(why), _) | (_, Err(why)) => return send_error(StatusCode::BAD_REQUEST, &why),
    };
    let paths: Vec<String> = query.all("path").map(String::from).collect();
    match project.review_files(review, (round, against), &paths) {
        Ok(files) => ok_json(&files, None),
        Err(e) => error_response(&e),
    }
}

const REVIEW_WAIT: std::time::Duration = std::time::Duration::from_secs(25);

pub(super) fn wait_for_review_change(
    project: &Member,
    review: &ReviewRef,
    query: &Query,
) -> Response {
    let since = match query.first("since") {
        None => None,
        Some(text) => match atm_common::review::ReviewVersion::parse(text) {
            Some(version) => Some(version),
            None => {
                return send_error(
                    StatusCode::BAD_REQUEST,
                    "since is a review's version: 16 hexadecimal digits",
                );
            }
        },
    };
    match project.review_changed_from(review, since, REVIEW_WAIT) {
        Ok(Some(version)) => ok_json(
            &review_pages::ReviewVersionAnswer {
                review: review.clone(),
                version,
            },
            None,
        ),
        Ok(None) => send(StatusCode::NO_CONTENT, Vec::new(), "text/plain", None, &[]),
        Err(e) => error_response(&e),
    }
}

pub(super) fn get_unsaved_live(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let base = query.first("base").filter(|b| !b.is_empty());
    let tag = match project.unsaved_live_stamp(base) {
        Ok(stamp) => stamp.map(|s| etag(&s)),
        Err(e) => return error_response(&e),
    };
    if let Some(tag) = &tag
        && unchanged(request, tag)
    {
        return not_modified(tag, &[]);
    }
    match project.unsaved_live(base) {
        Ok(page) => ok_json(&stamped(page, now_of(project)), tag.as_deref()),
        Err(e) => error_response(&e),
    }
}

fn change_of(
    project: &Project,
    review: &ReviewRef,
    comment: Option<&CommentId>,
) -> Option<ReviewChange> {
    let _t = atm_common::timings::phase("review change: its answer");
    review_pages::review_change(project, review, comment).ok()
}

fn with_change(project: &Project, header: ReviewHeader) -> ReviewAnswer {
    let _t = atm_common::timings::phase("review change: its answer");
    ReviewAnswer::of(project, header)
}

fn review_answer<T: Serialize>(
    now: Instant,
    made: bool,
    result: atm_common::Result<T>,
) -> Response {
    match result {
        Ok(body) => send(
            if made {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            },
            serde_json::to_vec(&stamped(body, now)).expect("JSON values always serialize"),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

fn post_review(project: &mut Project, body: &RequestBody, now: Instant) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|opening| review_requests::open_review(project, opening))
            .map(|header| with_change(project, header)),
    )
}

fn patch_review(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        false,
        body.request()
            .and_then(|closing| review_requests::close_review(project, review, &closing))
            .map(|header| with_change(project, header)),
    )
}

fn put_review_tasks(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        false,
        body.request()
            .and_then(|tasks| review_requests::set_review_tasks(project, review, &tasks))
            .map(|header| with_change(project, header)),
    )
}

fn put_review_baseline(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        false,
        body.request()
            .and_then(|baseline| review_requests::set_review_baseline(project, review, &baseline))
            .map(|header| with_change(project, header)),
    )
}

fn post_decision(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|decision| review_requests::submit_decision(project, review, &decision))
            .map(|header| with_change(project, header)),
    )
}

fn post_comment(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|comment| review_requests::add_comment(project, review, comment))
            .map(|id| CommentAnswer {
                review: review.clone(),
                change: change_of(project, review, Some(&id)),
                comment: id,
                reply_to: None,
            }),
    )
}

fn patch_comment(
    project: &mut Project,
    review: &ReviewRef,
    comment: &CommentId,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        false,
        body.request()
            .and_then(|update| {
                let _t = atm_common::timings::phase("review change: the comment updated");
                review_requests::update_comment(project, review, comment, update)
            })
            .map(|()| CommentAnswer {
                review: review.clone(),
                change: change_of(project, review, Some(comment)),
                comment: comment.clone(),
                reply_to: None,
            }),
    )
}

fn post_reply(
    project: &mut Project,
    review: &ReviewRef,
    comment: &CommentId,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|reply| review_requests::reply_to_comment(project, review, comment, &reply))
            .map(|id| CommentAnswer {
                review: review.clone(),
                change: change_of(project, review, Some(&id)),
                comment: id,
                reply_to: Some(comment.clone()),
            }),
    )
}

fn post_poke(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|poke| review_requests::poke_review(project, review, &poke))
            .map(|id| PokeAnswer {
                review: review.clone(),
                change: change_of(project, review, None),
                poke: id,
            }),
    )
}

fn post_reopening(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|reopening| review_requests::reopen_review(project, review, &reopening))
            .map(|header| with_change(project, header)),
    )
}

pub(super) fn get_drafts(project: &Member, review: &ReviewRef) -> Response {
    let listed = project
        .project_as_user()
        .and_then(|user| review_drafts::list_drafts(&user, review));
    match listed {
        Ok(drafts) => ok_json(
            &stamped(
                ReviewDrafts {
                    review: review.clone(),
                    drafts,
                },
                now_of(project),
            ),
            None,
        ),
        Err(e) => error_response(&e),
    }
}

fn post_draft(
    project: &mut Project,
    review: &ReviewRef,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|draft| review_drafts::add_draft(project, review, draft)),
    )
}

fn patch_draft(
    project: &mut Project,
    review: &ReviewRef,
    draft: &CommentId,
    body: &RequestBody,
    now: Instant,
) -> Response {
    review_answer(
        now,
        false,
        body.request()
            .and_then(|update| review_drafts::update_draft(project, review, draft, &update)),
    )
}

fn delete_draft(
    project: &mut Project,
    review: &ReviewRef,
    draft: &CommentId,
    body: &RequestBody,
    now: Instant,
) -> Response {
    if !body.request::<JsonObject>().is_ok_and(|o| o.fields == 0) {
        return send_error(
            StatusCode::BAD_REQUEST,
            "a draft is removed with an empty body ({})",
        );
    }
    review_answer(
        now,
        false,
        review_drafts::remove_draft(project, review, draft).map(|()| DraftRemoval {
            review: review.clone(),
            draft: draft.clone(),
            removed: true,
        }),
    )
}

/// Whether `path` is under a project's reviews (`/api/v2/workspaces/<w>/projects/<p>/reviews…`), where a POST, PATCH
/// or PUT may change something; on any other path those methods are refused as on a read-only server.
#[must_use]
pub fn is_reviews_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(
        parts.as_slice(),
        ["", "api", "v2", "workspaces", w, "projects", p, "reviews", ..] if !w.is_empty() && !p.is_empty()
    )
}

enum Route {
    OpenReview,
    CloseReview(ReviewRef),
    SetTasks(ReviewRef),
    SetBaseline(ReviewRef),
    Decide(ReviewRef),
    Comment(ReviewRef),
    UpdateComment(ReviewRef, CommentId),
    Reply(ReviewRef, CommentId),
    Poke(ReviewRef),
    Reopen(ReviewRef),
    AddDraft(ReviewRef),
    UpdateDraft(ReviewRef, CommentId),
    RemoveDraft(ReviewRef, CommentId),
}

fn route(method: &Method, resource: &[&str]) -> Result<Route, (StatusCode, &'static str)> {
    let review = |cr: &str| ReviewRef(cr.to_string());
    let comment = |c: &str| CommentId(c.to_string());
    Ok(match (method.as_str(), resource) {
        ("POST", []) => Route::OpenReview,
        ("PATCH", [cr]) => Route::CloseReview(review(cr)),
        ("PUT", [cr, "tasks"]) => Route::SetTasks(review(cr)),
        ("PUT", [cr, "baseline"]) => Route::SetBaseline(review(cr)),
        ("POST", [cr, "decisions"]) => Route::Decide(review(cr)),
        ("POST", [cr, "comments"]) => Route::Comment(review(cr)),
        ("PATCH", [cr, "comments", c]) => Route::UpdateComment(review(cr), comment(c)),
        ("POST", [cr, "comments", c, "replies"]) => Route::Reply(review(cr), comment(c)),
        ("POST", [cr, "pokes"]) => Route::Poke(review(cr)),
        ("POST", [cr, "reopenings"]) => Route::Reopen(review(cr)),
        ("POST", [cr, "drafts"]) => Route::AddDraft(review(cr)),
        ("PATCH", [cr, "drafts", d]) => Route::UpdateDraft(review(cr), comment(d)),
        ("DELETE", [cr, "drafts", d]) => Route::RemoveDraft(review(cr), comment(d)),
        (
            _,
            []
            | [_]
            | [
                _,
                "tasks" | "baseline" | "decisions" | "comments" | "pokes" | "reopenings" | "drafts",
            ]
            | [_, "comments" | "drafts", _]
            | [_, "comments", _, "replies"],
        ) => return Err((StatusCode::METHOD_NOT_ALLOWED, "not with this method")),
        _ => return Err((StatusCode::NOT_FOUND, "not found")),
    })
}

/// A review change, to its route by method and resource (the table above); the project is opened only for a route
/// there is.
#[must_use]
pub fn serve_review_change(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: &RequestBody,
) -> Response {
    let Some(rest) = path.strip_prefix("/api/v2/workspaces/") else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let [w, "projects", p, "reviews", resource @ ..] = parts.as_slice() else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    if resource.iter().any(|part| part.is_empty()) {
        return send_error(StatusCode::NOT_FOUND, "not found");
    }
    let route = match route(method, resource) {
        Ok(route) => route,
        Err((status, why)) => return send_error(status, why),
    };
    let Some(workspace) = workspace_id(w)
        .ok()
        .and_then(|w| projects.workspaces.get(&w))
    else {
        return send_error(StatusCode::NOT_FOUND, "unknown workspace");
    };
    let now = now_in(&workspace);
    let opening = atm_common::timings::phase("review change: the project opened as the user");
    let member = project_id(p).and_then(|p| workspace.member(&p));
    let mut project = match member.and_then(|m| m.project_as_user()) {
        Ok(project) => project,
        Err(e) => return error_response(&e),
    };
    drop(opening);
    let reviews = &mut project;
    match route {
        Route::OpenReview => post_review(reviews, body, now),
        Route::CloseReview(review) => patch_review(reviews, &review, body, now),
        Route::SetTasks(review) => put_review_tasks(reviews, &review, body, now),
        Route::SetBaseline(review) => put_review_baseline(reviews, &review, body, now),
        Route::Decide(review) => post_decision(reviews, &review, body, now),
        Route::Comment(review) => post_comment(reviews, &review, body, now),
        Route::UpdateComment(review, comment) => {
            patch_comment(reviews, &review, &comment, body, now)
        }
        Route::Reply(review, comment) => post_reply(reviews, &review, &comment, body, now),
        Route::Poke(review) => post_poke(reviews, &review, body, now),
        Route::Reopen(review) => post_reopening(reviews, &review, body, now),
        Route::AddDraft(review) => post_draft(reviews, &review, body, now),
        Route::UpdateDraft(review, draft) => patch_draft(reviews, &review, &draft, body, now),
        Route::RemoveDraft(review, draft) => delete_draft(reviews, &review, &draft, body, now),
    }
}

#[cfg(test)]
mod tests;
