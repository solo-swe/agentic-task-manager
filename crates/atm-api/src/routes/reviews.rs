//! A project's code reviews (docs/code-review-design.md §3.12, docs/multi-project-api.md §2.9, ATM-572): the only
//! routes that change anything. Each is one atm-lib call (`review_requests`), as the user. `serve_request` has
//! checked the request first: the Host, the Origin, the session token, a JSON body.
//!
//! | Method | Resource | Does |
//! |---|---|---|
//! | POST | `reviews` | open a review |
//! | PATCH | `reviews/<CR>` | close it |
//! | PUT | `reviews/<CR>/tasks` | the tasks it reviews |
//! | PUT | `reviews/<CR>/baseline` | the commit a live review's working copy is compared with (ATM-1123) |
//! | POST | `reviews/<CR>/decisions` | a reviewer's decision |
//! | POST | `reviews/<CR>/comments` | a new chain |
//! | PATCH | `reviews/<CR>/comments/<c>` | a comment's text or resolved box |
//! | POST | `reviews/<CR>/comments/<c>/replies` | a reply |
//! | POST | `reviews/<CR>/pokes` | a poke (ATM-611): a nudge its agent answers |
//! | POST | `reviews/<CR>/reopenings` | an approved or closed review opened again, with why (ATM-1111) |
//! | POST | `reviews/<CR>/drafts` | a draft of the user's (ATM-612), sent with their next decision |
//! | PATCH | `reviews/<CR>/drafts/<d>` | a draft's text |
//! | DELETE | `reviews/<CR>/drafts/<d>` | a draft thrown away |
//!
//! And one read here, as the user: `GET reviews/<CR>/drafts`, their drafts (another's are never shown).

use atm_common::Instant;
use atm_common::json_text::to_json;
use atm_common::review_draft::{Draft, DraftId};
use atm_lib::Project;
use atm_lib::review_drafts;
use atm_lib::review_pages::{self, ReviewChange, ReviewQuery};
use atm_lib::review_requests;
use atm_lib::reviews::{CommentId, ReviewRef};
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

/// `GET …/reviews?q=&status=&author=&reviewer=&task=&branch=`: the reviews the query keeps (`status` repeats; the
/// others are each their first value), the latest activity first, which need the user. Never cached: a review changes
/// with each comment.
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

/// A round's number from the query: none when it isn't given; else a whole number from 1, or why it isn't one.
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

/// `GET …/reviews/<CR>?round=&against=`: the review's page for one view, the whole change of a round (the latest when
/// none) or a round against an earlier one. Never cached, as the list, except a live review's page of its working copy
/// now (ATM-607): tagged from what it is made of (the reviews, the working copy's state, who asks), so the page's poll
/// gets a 304 without a diff being made while nothing changed.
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

/// `GET …/reviews/live?base=` (ATM-628): the working copy against `base` (else `HEAD`) as an unsaved live view, nothing
/// stored; tagged from the working copy's state as a live review's page is, so the page's poll gets a 304 while it is
/// the same.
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

/// A comment made or changed: its review, its ID, and what the change left a page to show (ATM-982), so the page
/// applies it without reading the review again; none when that couldn't be read, and the page reads it.
#[derive(Serialize)]
struct CommentAnswer<'a, C> {
    review: &'a str,
    comment: C,
    #[serde(skip_serializing_if = "Option::is_none")]
    change: Option<ReviewChange>,
}

/// A reply made: its review, its ID, the comment it answers, and what the change left a page to show.
#[derive(Serialize)]
struct ReplyAnswer<'a, C> {
    review: &'a str,
    comment: C,
    reply_to: &'a CommentId,
    #[serde(skip_serializing_if = "Option::is_none")]
    change: Option<ReviewChange>,
}

/// What a change to `comment` (or a reply to it) left `review` showing, for the page; none when it can't be read.
fn change_of(project: &Project, review: &ReviewRef, comment: &CommentId) -> Option<ReviewChange> {
    review_pages::review_change(project, review, Some(comment)).ok()
}

/// A poke made: its review and its ID.
#[derive(Serialize)]
struct PokeAnswer<'a, P> {
    review: &'a str,
    poke: P,
}

/// The user's drafts on a review.
#[derive(Serialize)]
struct DraftsAnswer<'a> {
    review: &'a str,
    drafts: Vec<Draft>,
}

/// A draft thrown away: its review, its ID, and that it is.
#[derive(Serialize)]
struct DraftRemoval<'a> {
    review: &'a str,
    draft: &'a DraftId,
    removed: bool,
}

/// The answer to a review request at `now`: 201 with what was made, 200 with what changed, or atm-lib's refusal.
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
            to_json(&stamped(body, now)).into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

/// `POST …/reviews`: a review opened (or a draft, or a live review).
fn post_review(project: &mut Project, body: &RequestBody, now: Instant) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|opening| review_requests::open_review(project, opening)),
    )
}

/// `PATCH …/reviews/<CR>`: the review closed.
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
            .and_then(|closing| review_requests::close_review(project, review, &closing)),
    )
}

/// `PUT …/reviews/<CR>/tasks`: the tasks it reviews, as a whole.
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
            .and_then(|tasks| review_requests::set_review_tasks(project, review, &tasks)),
    )
}

/// `PUT …/reviews/<CR>/baseline`: the commit a live review's working copy is compared with (ATM-1123).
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
            .and_then(|baseline| review_requests::set_review_baseline(project, review, &baseline)),
    )
}

/// `POST …/reviews/<CR>/decisions`: a reviewer's decision (or the user's, overriding who decides).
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
            .and_then(|decision| review_requests::submit_decision(project, review, &decision)),
    )
}

/// `POST …/reviews/<CR>/comments`: a new chain.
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
                review: &review.0,
                change: change_of(project, review, &id),
                comment: id,
            }),
    )
}

/// `POST …/reviews/live/comments` (ATM-628): an unsaved live view's first comment, which saves it as a live review;
/// answered as a comment is, its review the one saved. A refused comment saves nothing.
fn post_first_live_comment(project: &mut Project, body: &RequestBody, now: Instant) -> Response {
    review_answer(
        now,
        true,
        body.request()
            .and_then(|first| review_requests::save_live_review(project, &first))
            .map(|(header, id)| FirstLiveAnswer {
                change: change_of(project, &header.reference, &id),
                review: header.reference,
                comment: id,
            }),
    )
}

/// An unsaved live view's first comment made: the review it saved, the comment's ID, and what the page shows now.
#[derive(Serialize)]
struct FirstLiveAnswer {
    review: ReviewRef,
    comment: CommentId,
    #[serde(skip_serializing_if = "Option::is_none")]
    change: Option<ReviewChange>,
}

/// `PATCH …/reviews/<CR>/comments/<c>`: a comment's text, or its resolved box.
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
            .and_then(|update| review_requests::update_comment(project, review, comment, update))
            .map(|()| CommentAnswer {
                review: &review.0,
                change: change_of(project, review, comment),
                comment,
            }),
    )
}

/// `POST …/reviews/<CR>/comments/<c>/replies`: a reply.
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
            .map(|id| ReplyAnswer {
                review: &review.0,
                change: change_of(project, review, &id),
                comment: id,
                reply_to: comment,
            }),
    )
}

/// `POST …/reviews/<CR>/pokes` (ATM-611): a poke, with an optional message.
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
                review: &review.0,
                poke: id,
            }),
    )
}

/// `POST …/reviews/<CR>/reopenings` (ATM-1111): an approved or closed review opened again, with why; its header.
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
            .and_then(|reopening| review_requests::reopen_review(project, review, &reopening)),
    )
}

/// `GET …/reviews/<CR>/drafts` (ATM-612): the user's drafts on the review, read as the user; never cached.
pub(super) fn get_drafts(project: &Member, review: &ReviewRef) -> Response {
    let listed = project
        .project_as_user()
        .and_then(|user| review_drafts::list_drafts(&user, review));
    match listed {
        Ok(drafts) => ok_json(
            &stamped(
                DraftsAnswer {
                    review: &review.0,
                    drafts,
                },
                now_of(project),
            ),
            None,
        ),
        Err(e) => error_response(&e),
    }
}

/// `POST …/reviews/<CR>/drafts`: a draft.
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

/// `PATCH …/reviews/<CR>/drafts/<d>`: a draft's text.
fn patch_draft(
    project: &mut Project,
    review: &ReviewRef,
    draft: &DraftId,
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

/// `DELETE …/reviews/<CR>/drafts/<d>`: a draft thrown away; its body, if any, an empty object.
fn delete_draft(
    project: &mut Project,
    review: &ReviewRef,
    draft: &DraftId,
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
            review: &review.0,
            draft,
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

/// One of the routes of the table above.
enum Route {
    OpenReview,
    SaveLive,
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
    UpdateDraft(ReviewRef, DraftId),
    RemoveDraft(ReviewRef, DraftId),
}

/// The route for `method` on `resource` (past `reviews`): a resource no route has is 404, one the method isn't for
/// 405.
fn route(method: &Method, resource: &[&str]) -> Result<Route, (StatusCode, &'static str)> {
    let review = |cr: &str| ReviewRef(cr.to_string());
    let comment = |c: &str| CommentId(c.to_string());
    let draft = |d: &str| DraftId(d.to_string());
    Ok(match (method.as_str(), resource) {
        ("POST", []) => Route::OpenReview,
        // An unsaved live view's first comment saves it (ATM-628): `live` is never a review's reference
        ("POST", [review_pages::UNSAVED_LIVE, "comments"]) => Route::SaveLive,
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
        ("PATCH", [cr, "drafts", d]) => Route::UpdateDraft(review(cr), draft(d)),
        ("DELETE", [cr, "drafts", d]) => Route::RemoveDraft(review(cr), draft(d)),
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
    // As the user at the machine, never an agent's identity
    let member = project_id(p).and_then(|p| workspace.member(&p));
    let mut project = match member.and_then(|m| m.project_as_user()) {
        Ok(project) => project,
        Err(e) => return error_response(&e),
    };
    let reviews = &mut project;
    match route {
        Route::OpenReview => post_review(reviews, body, now),
        Route::SaveLive => post_first_live_comment(reviews, body, now),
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
