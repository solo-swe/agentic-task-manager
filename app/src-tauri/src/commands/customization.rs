//! The user's customization (docs/ui-simplification-design.md §6, ATM-903), each command the REST route of the same
//! resource: read, and replaced if it is still at the revision the page read (`api/v1/customization`'s `ETag` and
//! `If-Match`). The app and every browser read the same one, through atm-lib.

use atm_common::{Customization, Revision};
use atm_lib::customization::CustomizationSnapshot;
use tauri::State;

use super::request_body::RequestBody;
use super::state::{AppError, AppState};

/// `GET api/v1/customization`: `{customization, revision, kept}`.
///
/// # Errors
/// None: with nothing kept, the defaults.
#[tauri::command]
#[specta::specta]
pub async fn customization(state: State<'_, AppState>) -> Result<CustomizationSnapshot, AppError> {
    Ok(state.workspaces.runtime().customization())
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
    customization: RequestBody<Customization>,
    revision: Option<String>,
) -> Result<CustomizationSnapshot, AppError> {
    let customization = customization.request()?;
    let base = revision.as_deref().map(Revision::from_client);
    Ok(state
        .workspaces
        .runtime()
        .customize(&customization, base.as_ref())?)
}

#[cfg(test)]
mod tests;
