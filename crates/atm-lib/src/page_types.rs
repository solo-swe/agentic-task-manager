//! The types the dashboard sends (ATM-1195), as TypeScript: written by `src/bin/export-types.rs` (`cargo make types`)
//! into `.generated/dashboard/requests.ts` (the dashboard's `$generated/requests`), before the dashboard is built, so
//! the page's requests are checked against what atm reads. Each request named here brings the types it holds with it.

use atm_common::Customization;
use specta::Types;
use specta_typescript::Typescript;

use crate::changes::CommentRequest;
use crate::edit::TaskEditRequest;
use crate::inbox::{NewTask, StatusMove};
use crate::review_drafts::{DraftUpdate, NewDraft};
use crate::review_requests::{
    CommentUpdate, Decision, NewComment, NewPoke, NewReply, ReviewBaseline, ReviewClosing,
    ReviewOpening, ReviewReopening, ReviewTasks,
};

/// The top of the file written: what made it, and that it isn't edited.
const HEADER: &str = "// The types the dashboard sends atm, written by `cargo make types` from atm-lib's (ATM-1195).\n\
                      // Generated, never committed and never edited: change the Rust types instead.";

/// Every request the page sends, the app's commands and the REST routes alike.
#[must_use]
pub fn page_types() -> Types {
    Types::default()
        .register::<NewTask>()
        .register::<StatusMove>()
        .register::<TaskEditRequest>()
        .register::<CommentRequest>()
        .register::<Customization>()
        .register::<ReviewOpening>()
        .register::<ReviewClosing>()
        .register::<ReviewTasks>()
        .register::<ReviewBaseline>()
        .register::<ReviewReopening>()
        .register::<Decision>()
        .register::<NewComment>()
        .register::<NewReply>()
        .register::<NewPoke>()
        .register::<CommentUpdate>()
        .register::<NewDraft>()
        .register::<DraftUpdate>()
}

/// [`page_types`] as one TypeScript file.
///
/// # Errors
/// `Failed` with the exporter's message: a type TypeScript can't hold.
pub fn page_typescript() -> atm_common::Result<String> {
    Typescript::default()
        .header(HEADER)
        .export(&page_types(), specta_serde::Format)
        .map_err(|e| atm_common::Error::failed(format!("the page's types: {e}")))
}

#[cfg(test)]
mod tests;
