use super::Status;
use crate::TaskHandle;

/// Which reviews to list; the default lists them all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReviewFilter {
    /// Only these statuses (none: any).
    pub statuses: Vec<Status>,
    /// Only reviews of this task (its key).
    pub task: Option<TaskHandle>,
    /// Only reviews updated at or after this.
    pub changed_since: Option<crate::Instant>,
}

/// Which chains to list; the default lists them all.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommentFilter {
    /// Only chains with an open top-level comment.
    pub open_only: bool,
}
