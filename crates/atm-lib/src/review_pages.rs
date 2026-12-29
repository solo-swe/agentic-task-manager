use atm_common::review_draft::Draft;
use atm_common::{Error, Result};
use serde::Deserialize;

use crate::project::Project;
use crate::reviews::{
    self, Actor, Anchor, Review, ReviewFilter, ReviewHeader, ReviewId, ReviewRef, ReviewStore,
    Round, Status, rounds,
};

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
pub use ownership::{OtherWriters, ReviewLines, review_lines};
pub use page::*;
pub use patches::*;
pub use view::{
    CommentOrigin, ReviewView, ReviewViews, ShownChain, ShownComment, ShownDraft, SubmoduleMove,
    ViewFile, ViewPlacement,
};
use view::{
    FIRST_PATCH_BYTES, PageRounds, ViewKey, drafts_of, keep_first_patches, placed_with, shown_with,
    view, view_of,
};
pub use waiting::*;

#[cfg(test)]
mod tests;
