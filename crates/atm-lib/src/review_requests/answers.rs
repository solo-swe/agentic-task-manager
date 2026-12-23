//! What the review requests answer beside a review's header (ATM-1199), the same from the REST routes and the app's
//! commands: a comment, a reply, a poke, the user's drafts, a draft thrown away.

use atm_common::review_draft::Draft;
use serde::Serialize;

use crate::review_pages::ReviewChange;
use crate::reviews::{CommentId, ReviewRef};

/// A comment made or changed, or a reply made: its review, its ID, the comment a reply answers, and what the change
/// left a page to show (ATM-982), so the page applies it without reading the review again; none when that couldn't be
/// read, and the page reads it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct CommentAnswer {
    pub review: ReviewRef,
    pub comment: CommentId,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = CommentId)]
    pub reply_to: Option<CommentId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReviewChange)]
    pub change: Option<ReviewChange>,
}

/// A poke made: its review and its ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct PokeAnswer {
    pub review: ReviewRef,
    pub poke: CommentId,
}

/// The user's drafts on a review (another's are never shown).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ReviewDrafts {
    pub review: ReviewRef,
    pub drafts: Vec<Draft>,
}

/// A draft thrown away: its review, its ID, and that it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DraftRemoval {
    pub review: ReviewRef,
    pub draft: CommentId,
    pub removed: bool,
}
