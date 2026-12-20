//! What a review store is asked with (docs/code-review-design.md §3.10): a new review, a new round, and which reviews
//! or chains to list.

use super::{Actor, FileChange, Patch, RoundKind, Status};
use crate::TaskHandle;

/// A new review (§3.2): its header's fields, and its first round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewReview {
    /// One line.
    pub title: String,
    /// The author's summary, in Markdown.
    pub summary: String,
    /// The tasks it reviews, each by its key (its ID in a project without keys).
    pub tasks: Vec<TaskHandle>,
    /// Whose change it is; none when not known yet (see `ReviewHeader::author`).
    pub author: Option<Actor>,
    /// Who decides it; empty: anyone but the author.
    pub reviewers: Vec<Actor>,
    /// The commit its work starts from, when its first round is a commit round: the start of the range it was made of.
    pub baseline: Option<crate::ObjectId>,
    /// Draft, open or live.
    pub status: Status,
    /// Its first round.
    pub first: NewRound,
}

/// A new live review (ADR-018 §3, C12; ATM-1123): the working copy against `baseline`, with no round, no task and no
/// summary. It is commented on and closed, never approved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLiveReview {
    /// One line.
    pub title: String,
    /// Whose working copy it is: the agent at work there, or the person who opened it.
    pub author: Option<Actor>,
    /// Who looks at it; empty: anyone but the author.
    pub reviewers: Vec<Actor>,
    /// The commit the working copy is shown against.
    pub baseline: crate::ObjectId,
}

/// A new round: what it was made from, its files and its diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRound {
    /// What it was made from.
    pub kind: RoundKind,
    /// The submodule its commits are in, none for the project's own (ATM-583).
    pub submodule: Option<String>,
    /// Its files.
    pub files: Vec<FileChange>,
    /// Its diff.
    pub patch: Patch,
    /// Who makes it.
    pub by: Actor,
    /// Its author's note on it, in Markdown (ATM-1115); none for a round without one.
    pub note: Option<String>,
}

/// Which reviews to list; the default lists them all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReviewFilter {
    /// Only these statuses (none: any).
    pub statuses: Vec<Status>,
    /// Only reviews of this task (its key).
    pub task: Option<TaskHandle>,
}

/// Which chains to list; the default lists them all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommentFilter {
    /// Only chains with an open top-level comment.
    pub open_only: bool,
}
