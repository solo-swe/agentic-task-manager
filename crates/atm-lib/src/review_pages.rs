//! What the reviews' pages read (docs/code-review-design.md §3.11, ATM-574): the list (search and filters, the latest
//! activity first, which need the user), and a review's page for one view of it: the whole change of a round, or a
//! round against an earlier one (§3.6), each file with its patch and the two sides to read it from (a commit, or a
//! tree a round is rebuilt to from its diff), and every chain placed in the round shown, or drifted. Both front ends
//! answer these (the REST API's read routes, the app's commands), with the project opened as the user.

use atm_common::review_draft::{Draft, Place};
use atm_common::{Error, Result, TASK_DIR};
use serde::Deserialize;

use crate::project::Project;
use crate::reviews::{
    self, Actor, Anchor, Chain, FileStore, Patch, Review, ReviewFilter, ReviewHeader, ReviewId,
    ReviewRef, ReviewStore, Round, RoundKind, Status, rounds,
};
use atm_review::rounds::RoundDiffs;

fn me(project: &Project) -> Actor {
    project
        .actor()
        .cloned()
        .unwrap_or_else(|| Actor::User(String::new()))
}

mod list;
mod ownership;
mod page;
mod patches;
mod view;
mod waiting;

pub use list::*;
pub(crate) use ownership::commit_owners;
pub use ownership::{ReviewLines, review_lines};
pub use page::*;
pub use patches::*;
#[cfg(test)]
use view::round_of;
pub use view::{
    CommentOrigin, ReviewView, ShownChain, ShownComment, ShownDraft, SubmoduleMove, ViewFile,
    ViewPlacement,
};
use view::{drafts_of, shown_with};
pub use waiting::*;

#[cfg(test)]
mod tests;
