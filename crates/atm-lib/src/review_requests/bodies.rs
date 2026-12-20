//! The request bodies the app and the browser send about reviews (each with `deny_unknown_fields`), and their texts
//! checked as the CLI checks its arguments.

use atm_common::{Error, Result};
use serde::Deserialize;

use crate::reviews::{Side, Status};

/// The longest text a request takes (a comment, a summary, a reason): a page's, not a file's.
pub const MAX_TEXT: usize = 100_000;

/// What a new review's first round is made from: a range or the working copy (files as they are are no longer
/// reviewed, CR-471: a document is reviewed as the commit adding it).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ChangeToReview {
    /// A commit range, `BASE..HEAD`.
    #[serde(default)]
    pub range: Option<String>,
    /// The working copy's changes, against `base` (else `HEAD`).
    #[serde(default)]
    pub uncommitted: bool,
    #[serde(default)]
    pub base: Option<String>,
}

/// How a new review starts.
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStart {
    /// Waiting on its reviewers (its tasks in progress go in review).
    #[default]
    Open,
    /// The author's, not sent yet.
    Draft,
    /// Reviewed as it is made, on the working copy.
    Live,
}

/// `POST …/reviews`: a new review.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewOpening {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    /// Each as a person names it ([`crate::reviews::task_handle`])
    #[serde(default)]
    pub tasks: Vec<String>,
    #[serde(default)]
    pub reviewers: Vec<String>,
    #[serde(default)]
    pub start: ReviewStart,
    /// What it reviews; a live review is always the working copy (its `base` only)
    #[serde(default)]
    pub change: ChangeToReview,
}

/// `POST …/reviews/<CR>/comments`: a new chain, on a file's lines (or the whole file), or the review as a whole.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NewComment {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub lines: Option<(u32, u32)>,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub quote: Option<String>,
    /// The round it is on; the latest when none is named
    #[serde(default)]
    pub round: Option<u32>,
    pub body: String,
}

/// `POST …/reviews/live/comments` (ATM-628): an unsaved live view's first comment, which saves it, against `base`
/// (else `HEAD`). A live review's comment is on no round.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FirstLiveComment {
    #[serde(default)]
    pub base: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub lines: Option<(u32, u32)>,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub quote: Option<String>,
    pub body: String,
}

impl FirstLiveComment {
    /// The comment it carries, on no round.
    #[must_use]
    pub fn comment(&self) -> NewComment {
        NewComment {
            path: self.path.clone(),
            lines: self.lines,
            side: self.side,
            quote: self.quote.clone(),
            round: None,
            body: self.body.clone(),
        }
    }
}

/// `POST …/comments/<c>/replies`: a reply.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NewReply {
    pub body: String,
}

/// `POST …/reviews/<CR>/pokes`: a poke (ATM-611), with an optional message.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NewPoke {
    #[serde(default)]
    pub body: Option<String>,
}

/// `PATCH …/comments/<c>`: a comment's text (one's own), or a top-level comment's resolved box; one of them.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CommentUpdate {
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub resolved: Option<bool>,
}

/// A reviewer's decision, as the page names it.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    Approve,
    RequestChanges,
    Comment,
}

/// `POST …/reviews/<CR>/decisions`: a reviewer's decision, with a comment on the whole review.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub decision: DecisionKind,
    #[serde(default)]
    pub body: Option<String>,
    /// The person's explicit override of who may decide (their own review, say), with why: recorded in the review
    #[serde(default)]
    pub override_rules: Option<RulesOverride>,
}

/// A person's override of a review's rule on who decides it, and why (docs/code-review-design.md §3.2).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct RulesOverride {
    pub reason: String,
}

/// `PATCH …/reviews/<CR>`: the review closed without approval (the one change of a review's own fields a page makes).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewClosing {
    /// Always `closed`.
    pub status: Status,
    pub reason: String,
    /// Its tasks rejected too
    #[serde(default)]
    pub reject_tasks: bool,
    /// Its tasks in review skipped, a person's *Skip task* (ATM-1111): the review closes with them, the reason theirs.
    /// Not with `reject_tasks`
    #[serde(default)]
    pub skip_tasks: bool,
}

/// `POST …/reviews/<CR>/reopenings`: an approved or closed review opened again by a person (ATM-1111), with why.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewReopening {
    pub reason: String,
}

/// `PUT …/reviews/<CR>/tasks`: the tasks it reviews, as a whole.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewTasks {
    /// Each as a person names it ([`crate::reviews::task_handle`])
    pub tasks: Vec<String>,
}

/// `PUT …/reviews/<CR>/baseline`: the revision a live review's working copy is compared with (ATM-1123), a commit or
/// a branch, resolved to its commit.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewBaseline {
    pub baseline: String,
}

/// A page's JSON, as `body` reads it (the request's text, or the app's argument), as the request it is.
///
/// # Errors
/// `Invalid` naming what doesn't fit (an unknown field, a missing one).
pub fn request_from<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(body: D) -> Result<T> {
    T::deserialize(body).map_err(|e| Error::Invalid(format!("not this request: {e}")))
}

/// A request's text, checked: not empty, at most [`MAX_TEXT`] characters.
///
/// # Errors
/// `Invalid` when it is empty or only spaces, `TooLarge` when it is longer.
pub(crate) fn checked_text<'t>(what: &str, text: &'t str) -> Result<&'t str> {
    if text.trim().is_empty() {
        return Err(Error::Invalid(format!("{what} is empty")));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(Error::TooLarge(format!(
            "{what} is longer than {MAX_TEXT} characters"
        )));
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
