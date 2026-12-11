//! The user's customization (docs/ui-simplification-design.md §6, ATM-903), each command the REST route of the same
//! resource: read, and replaced if it is still at the revision the page read (`api/v1/customization`'s `ETag` and
//! `If-Match`). The app and every browser read the same one, through atm-lib.

use atm_common::{Customization, Revision};
use atm_lib::review_requests::request_from;
use serde_json::json;
use tauri::State;

use super::inbox::object;
use super::reviews::ReviewRequest;
use super::state::{AppError, AppState, Json};

/// `GET api/v1/customization`: `{customization, revision, kept}`.
///
/// # Errors
/// None: with nothing kept, the defaults.
#[tauri::command]
#[specta::specta]
pub async fn customization(state: State<'_, AppState>) -> Result<Json, AppError> {
    Ok(Json(json!(state.workspaces.runtime().customization())))
}

/// `PUT api/v1/customization`: `customization` kept if what is kept is still at `revision` (whatever it is at without
/// one); `{customization, revision, kept}` afterwards.
///
/// # Errors
/// A body that isn't a customization or a view that can't be kept (`Invalid`), a revision another window changed
/// since (`Conflict`), the store.
#[tauri::command]
#[specta::specta]
pub async fn customize(
    state: State<'_, AppState>,
    customization: ReviewRequest,
    revision: Option<String>,
) -> Result<Json, AppError> {
    let customization: Customization = request_from(object(customization)?)?;
    let base = revision.as_deref().map(Revision::from_client);
    Ok(Json(json!(
        state
            .workspaces
            .runtime()
            .customize(&customization, base.as_ref())?
    )))
}

#[cfg(test)]
mod tests;
