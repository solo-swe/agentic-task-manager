//! A merge tried with no worktree (ADR-018 §5.2): what merging one branch into another would give, worked out in the
//! clone's objects only (in git, `merge-tree`), so a branch checked out nowhere is merged without touching a working
//! copy.

use atm_common::{ObjectId, ProjectPath};

/// What merging a task's branch into the shared branch would give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeTrial {
    /// The shared branch holds every commit of the task's branch already: nothing to merge.
    Contained,
    /// The branches merge with no conflict, to this tree.
    Clean { tree: ObjectId },
    /// The branches conflict in these files.
    Conflicted { paths: Vec<ProjectPath> },
}
