use atm_common::review_draft::Draft;
use serde::Serialize;

use crate::Project;
use crate::review_pages::ReviewChange;
use crate::reviews::{CommentId, ReviewHeader, ReviewRef};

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

/// A poke made: its review, its ID, and what it left a page to show, as [`CommentAnswer`]'s.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct PokeAnswer {
    pub review: ReviewRef,
    pub poke: CommentId,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReviewChange)]
    pub change: Option<ReviewChange>,
}

/// A review opened, decided, closed, reopened or given tasks or a baseline: its header, and what the change left a page
/// showing it to apply (ATM-1357), as [`CommentAnswer`]'s, so the page shows it at once without reading the review.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ReviewAnswer {
    #[serde(flatten)]
    pub header: ReviewHeader,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReviewChange)]
    pub change: Option<ReviewChange>,
}

impl ReviewAnswer {
    /// `header`'s review as `project` holds it now; no change when it can't be read, and the page reads the review.
    #[must_use]
    pub fn of(project: &Project, header: ReviewHeader) -> Self {
        Self {
            change: crate::review_pages::review_change(project, &header.reference, None).ok(),
            header,
        }
    }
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
