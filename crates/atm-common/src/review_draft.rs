//! A reviewer's drafts (ATM-612, from CR-2): comments and replies written for a review and sent together, with its
//! decision or on their own. They are the reviewer's alone until then, kept by atm-db's `DraftStore`, never in the
//! review's folder; what a draft may be asked as, and how it is sent, is atm-lib's.

use serde::{Deserialize, Serialize};

use crate::Instant;
use crate::review::{CommentId, Side};

/// Where a draft goes once sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Place {
    /// A new chain: on a file's lines (or the whole file), or the review as a whole; `round` none only on a live
    /// review, for what is there when it is sent.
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

/// A draft's ID among a person's drafts on a review: `d1`, `d2`, …, never reused there.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DraftId(pub String);

impl std::fmt::Display for DraftId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why atm didn't send a draft the last time it was sent (ATM-1127): what sending it refused, kept on the draft so the
/// page shows it there; gone once it is changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Refusal(pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A draft, as a person wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draft {
    pub id: DraftId,
    /// When it was written, or last changed
    pub at: Instant,
    pub body: String,
    #[serde(flatten)]
    pub place: Place,
    /// Kept as it was typed, its box not done with (ATM-883): never sent
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unfinished: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<Refusal>,
}

impl Draft {
    /// It would start a chain, open once sent: what an approval can't be made with. An unfinished one is never sent.
    #[must_use]
    pub fn is_top_level(&self) -> bool {
        !self.unfinished && matches!(self.place, Place::Comment { .. })
    }
}

/// A person's drafts on a review, as kept: kept even with none left, so the next draft's number is never one given
/// before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftList {
    /// The last number given
    pub next: u32,
    pub drafts: Vec<Draft>,
}

impl DraftList {
    /// A new draft at the end, numbered after the last given: it.
    pub fn push(&mut self, at: Instant, body: String, place: Place, unfinished: bool) -> Draft {
        self.next += 1;
        let draft = Draft {
            id: DraftId(format!("d{}", self.next)),
            at,
            body,
            place,
            unfinished,
            refusal: None,
        };
        self.drafts.push(draft.clone());
        draft
    }
}

#[cfg(test)]
mod tests;
