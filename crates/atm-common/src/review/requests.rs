//! What a review store is asked with (docs/code-review-design.md §3.10): which reviews or chains to list. A new review
//! and its rounds are atm-review's model values (ATM-1177).

use super::Status;
use crate::TaskHandle;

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
