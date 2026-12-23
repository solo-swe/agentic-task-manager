//! A reviewer's draft (ATM-612, ATM-1175), as it is shown to them: one of their comments in the review in the Draft
//! state, the review store's like any other, shown to its author only until they publish it.

use serde::{Deserialize, Serialize};

use crate::Instant;
use crate::review::{CommentId, Side};

/// Where a draft is: a chain of its own, or a reply in another's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case", rename = "DraftPlace")]
pub enum Place {
    /// A new chain: on a file's lines (or the whole file), or the review as a whole; `round` none on a live review.
    Comment {
        path: Option<String>,
        lines: Option<(u32, u32)>,
        side: Side,
        quote: Option<String>,
        round: Option<u32>,
    },
    /// A reply to a comment.
    Reply { to: CommentId },
}

/// A draft, as its author sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Draft {
    pub id: CommentId,
    /// When it was written
    pub at: Instant,
    pub body: String,
    #[serde(flatten)]
    pub place: Place,
}

impl Draft {
    /// It starts a chain, open once published: what an approval can't be made with.
    #[must_use]
    pub fn is_top_level(&self) -> bool {
        matches!(self.place, Place::Comment { .. })
    }
}
