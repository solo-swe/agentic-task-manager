//! The review and draft commands (ATM-572, ATM-612), each the REST route of the same name, acting as the user, each
//! answering atm-lib's type for it (ATM-1199).

use atm_common::review_draft::Draft;
use atm_common::{ProjectId, WorkspaceId};
use atm_lib::review_pages::{self, ReviewChange};
use atm_lib::review_requests::{
    CommentAnswer, CommentUpdate, Decision, DraftRemoval, NewComment, PokeAnswer, ReviewClosing,
    ReviewDrafts, ReviewOpening,
};
use atm_lib::reviews::{CommentId, ReviewHeader, ReviewRef};
use atm_lib::{Project, Workspaces};
use atm_lib::{review_drafts, review_requests};
use tauri::State;

use super::request_body::RequestBody;
use super::state::{AppError, AppState};

/// Project `p` of workspace `w`, opened to act as the user (never an agent's identity).
pub(super) fn as_user(
    workspaces: &Workspaces,
    w: &WorkspaceId,
    p: &ProjectId,
) -> Result<atm_lib::Project, AppError> {
    Ok(workspaces.workspace(w)?.member(p)?.project_as_user()?)
}

pub(super) fn review_ref(review: &str) -> ReviewRef {
    ReviewRef(review.to_string())
}

fn comment_id(comment: &str) -> CommentId {
    CommentId(comment.to_string())
}

// The app's review commands (docs/code-review-design.md §3.12, ATM-572): each the REST route of the same name, the same
// atm-lib call as its `atm review …` command, acting as the user. Only ever on the user's action in the page (a new
// exception to I27, beside connecting agents and installing an update); CompMD's frames, which show the comments,
// still call nothing (I25).

/// `POST …/reviews`: a review opened (or a draft, or a live review).
///
/// # Errors
/// No such workspace or project; a body that isn't one; what the review's rules refuse.
#[tauri::command]
#[specta::specta]
pub async fn create_review(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    opening: RequestBody<ReviewOpening>,
) -> Result<ReviewHeader, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let opening = opening.request()?;
    Ok(review_requests::open_review(&mut project, opening)?)
}

/// `PATCH …/reviews/<CR>`: the review closed.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn close_review(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    closing: RequestBody<ReviewClosing>,
) -> Result<ReviewHeader, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let closing = closing.request()?;
    Ok(review_requests::close_review(
        &mut project,
        &review_ref(&review),
        &closing,
    )?)
}

/// `PUT …/reviews/<CR>/tasks`: the tasks it reviews, as a whole.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn set_review_tasks(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    tasks: Vec<String>,
) -> Result<ReviewHeader, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let wanted = review_requests::ReviewTasks { tasks };
    Ok(review_requests::set_review_tasks(
        &mut project,
        &review_ref(&review),
        &wanted,
    )?)
}

/// `PUT …/reviews/<CR>/baseline`: the commit a live review's working copy is compared with (ATM-1123), from a
/// revision (a commit or a branch).
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn set_review_baseline(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    baseline: String,
) -> Result<ReviewHeader, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let wanted = review_requests::ReviewBaseline { baseline };
    Ok(review_requests::set_review_baseline(
        &mut project,
        &review_ref(&review),
        &wanted,
    )?)
}

/// `POST …/reviews/<CR>/decisions`: a reviewer's decision.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn submit_review_decision(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    decision: RequestBody<Decision>,
) -> Result<ReviewHeader, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let decision = decision.request()?;
    Ok(review_requests::submit_decision(
        &mut project,
        &review_ref(&review),
        &decision,
    )?)
}

/// `POST …/reviews/<CR>/comments`: a new chain, on a live review or another alike (an unsaved live view is no review:
/// the page creates it first).
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn add_review_comment(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    comment: RequestBody<NewComment>,
) -> Result<CommentAnswer, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    let comment = comment.request()?;
    let review = review_ref(&review);
    let id = review_requests::add_comment(&project, &review, comment)?;
    Ok(CommentAnswer {
        change: change_of(&project, &review, &id),
        review,
        comment: id,
        reply_to: None,
    })
}

/// What a change to `comment` (or a reply to it) left `review` showing, for the page to apply without reading the
/// review again (ATM-982); none when it can't be read, and the page reads it.
fn change_of(project: &Project, review: &ReviewRef, comment: &CommentId) -> Option<ReviewChange> {
    review_pages::review_change(project, review, Some(comment)).ok()
}

/// `PATCH …/reviews/<CR>/comments/<c>`: a comment's text (one's own), or its resolved box.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn update_review_comment(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    comment: String,
    update: RequestBody<CommentUpdate>,
) -> Result<CommentAnswer, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    let update = update.request()?;
    let (review, comment) = (review_ref(&review), comment_id(&comment));
    review_requests::update_comment(&project, &review, &comment, update)?;
    Ok(CommentAnswer {
        change: change_of(&project, &review, &comment),
        review,
        comment,
        reply_to: None,
    })
}

/// `POST …/reviews/<CR>/comments/<c>/replies`: a reply.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn reply_to_review_comment(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    comment: String,
    body: String,
) -> Result<CommentAnswer, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    let reply = review_requests::NewReply { body };
    let (review, comment) = (review_ref(&review), comment_id(&comment));
    let id = review_requests::reply_to_comment(&project, &review, &comment, &reply)?;
    Ok(CommentAnswer {
        change: change_of(&project, &review, &id),
        review,
        comment: id,
        reply_to: Some(comment),
    })
}

/// `POST …/reviews/<CR>/pokes` (ATM-611): a poke, with an optional message.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn poke_review(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    body: Option<String>,
) -> Result<PokeAnswer, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    let poke = review_requests::NewPoke { body };
    let review = review_ref(&review);
    let id = review_requests::poke_review(&project, &review, &poke)?;
    Ok(PokeAnswer { review, poke: id })
}

/// `POST …/reviews/<CR>/reopenings` (ATM-1111): an approved or closed review opened again, with why.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn reopen_review(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    reason: String,
) -> Result<ReviewHeader, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let reopening = review_requests::ReviewReopening { reason };
    Ok(review_requests::reopen_review(
        &mut project,
        &review_ref(&review),
        &reopening,
    )?)
}

/// `GET …/reviews/<CR>/drafts` (ATM-612): the user's drafts on the review.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn list_review_drafts(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
) -> Result<ReviewDrafts, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    let review = review_ref(&review);
    let drafts = review_drafts::list_drafts(&project, &review)?;
    Ok(ReviewDrafts { review, drafts })
}

/// `POST …/reviews/<CR>/drafts`: a draft of the user's.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn add_review_draft(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    draft: RequestBody<review_drafts::NewDraft>,
) -> Result<Draft, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    let draft = draft.request()?;
    Ok(review_drafts::add_draft(
        &project,
        &review_ref(&review),
        draft,
    )?)
}

/// `PATCH …/reviews/<CR>/drafts/<d>`: a draft's text.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn update_review_draft(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    draft: String,
    body: String,
) -> Result<Draft, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    Ok(review_drafts::update_draft(
        &project,
        &review_ref(&review),
        &comment_id(&draft),
        &review_drafts::DraftUpdate { body },
    )?)
}

/// `DELETE …/reviews/<CR>/drafts/<d>`: a draft thrown away.
///
/// # Errors
/// As [`create_review`].
#[tauri::command]
#[specta::specta]
pub async fn remove_review_draft(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    review: String,
    draft: String,
) -> Result<DraftRemoval, AppError> {
    let project = as_user(&state.workspaces, &workspace, &project)?;
    let (review, draft) = (review_ref(&review), comment_id(&draft));
    review_drafts::remove_draft(&project, &review, &draft)?;
    Ok(DraftRemoval {
        review,
        draft,
        removed: true,
    })
}

#[cfg(test)]
mod tests;
