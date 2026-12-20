//! Where a task is worked and how its work lands, by the project's branches setting (ADR-018 §5): the decisions, with
//! no I/O. The loop, the rounds and approval ask these, then do what they say through the project's version control.
//!
//! - `shared` (the default): every task is worked on the shared branch; nothing is switched or merged.
//! - `task`: a task is worked on `atm/<KEY>`, made from the shared branch when it is claimed; its rounds are that
//!   branch's range; approval merges it into the shared branch with no worktree, unless a worktree has the shared
//!   branch checked out, where its agent merges it; a conflict goes back to the agent.

use atm_common::project_info::Branches;
use atm_common::{BranchName, Error, ObjectId, ProjectPath, Result, TaskKey, WorktreePath};
use atm_vcs::MergeTrial;

/// The folder of atm's own files: a switch carries its changes over (the claim itself writes the task file), so they
/// never refuse one.
const ATM_FOLDER: &str = ".agentic-task-manager/";

/// A task's own branch, under `branches: task`: made from the shared branch and merged back into it. Its first round
/// runs from where it meets the shared branch (their merge base) to its tip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskBranch {
    name: BranchName,
    shared: BranchName,
}

impl TaskBranch {
    /// `atm/<KEY>`, from `shared`.
    #[must_use]
    pub fn of(key: &TaskKey, shared: &BranchName) -> Self {
        Self {
            name: BranchName::of_task(key),
            shared: shared.clone(),
        }
    }

    /// `atm/<KEY>`.
    #[must_use]
    pub fn name(&self) -> &BranchName {
        &self.name
    }

    /// The branch it is made from and merged into.
    #[must_use]
    pub fn shared(&self) -> &BranchName {
        &self.shared
    }
}

/// The branch a task's commits go to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkBranch {
    /// The shared branch, among the other tasks' commits; a round is the range its agent names.
    Shared(BranchName),
    /// The task's own branch; a round is that branch's range.
    Own(TaskBranch),
}

/// Where task `key` is worked, by `branches`, with `shared` the project's shared branch.
#[must_use]
pub fn work_branch(branches: Branches, key: &TaskKey, shared: &BranchName) -> WorkBranch {
    match branches {
        Branches::Shared => WorkBranch::Shared(shared.clone()),
        Branches::Task => WorkBranch::Own(TaskBranch::of(key, shared)),
    }
}

/// The worktree a task is claimed in, as its version control reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopy {
    /// The branch checked out; none on a detached head.
    pub branch: Option<BranchName>,
    /// The files changed and not committed (untracked ones too).
    pub uncommitted: Vec<ProjectPath>,
}

/// What a claim does to its worktree's branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchStep {
    /// Nothing: the shared way, or the task's branch is checked out already.
    Stay,
    /// The task's branch is made from the shared branch's tip and checked out.
    Create(TaskBranch),
    /// The task's branch, made before (an earlier claim, a handed-back review), is checked out.
    Switch(TaskBranch),
}

/// What claiming task `key` in `copy` does to its branch, `task_branch` saying whether `atm/<KEY>` is in the clone.
///
/// # Errors
/// `Refused` when the task's branch must be checked out and the worktree has changes not committed (other than atm's
/// own files), naming them: they would be carried onto the task's branch, or lost to it.
pub fn branch_on_claim(
    branches: Branches,
    key: &TaskKey,
    shared: &BranchName,
    copy: &WorkingCopy,
    task_branch: TaskBranchPresence,
) -> Result<BranchStep> {
    let WorkBranch::Own(branch) = work_branch(branches, key, shared) else {
        return Ok(BranchStep::Stay);
    };
    if copy.branch.as_ref() == Some(branch.name()) {
        return Ok(BranchStep::Stay);
    }
    let uncommitted: Vec<&ProjectPath> = copy
        .uncommitted
        .iter()
        .filter(|path| !path.as_str().starts_with(ATM_FOLDER))
        .collect();
    if !uncommitted.is_empty() {
        return Err(Error::Refused(refusal(key, &branch, &uncommitted)));
    }
    Ok(match task_branch {
        TaskBranchPresence::Absent => BranchStep::Create(branch),
        TaskBranchPresence::Present => BranchStep::Switch(branch),
    })
}

/// Whether a task's branch is in the clone yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskBranchPresence {
    Absent,
    Present,
}

/// The most files a refusal names; the rest are counted.
const NAMED_FILES: usize = 5;

fn refusal(key: &TaskKey, branch: &TaskBranch, uncommitted: &[&ProjectPath]) -> String {
    let named: Vec<&str> = uncommitted
        .iter()
        .take(NAMED_FILES)
        .map(|path| path.as_str())
        .collect();
    let more = match uncommitted.len().saturating_sub(NAMED_FILES) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!(
        "{key} is worked on its own branch, {}, and this worktree has changes not committed: {}{more}. Commit or \
         stash them, then claim it again.",
        branch.name(),
        named.join(", ")
    )
}

/// What approving a task does with its branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalMerge {
    /// Nothing to merge: the shared way, or the shared branch holds the task's branch already.
    Nothing,
    /// The merge is committed with no worktree and the shared branch moved to it (to this tree).
    MoveShared { tree: ObjectId },
    /// This worktree has the shared branch checked out: moving the branch under it would leave its files behind, so
    /// the agent merges there when the approved task comes back to it.
    InWorktree(WorktreePath),
    /// The branches conflict: the task goes back to its agent, who merges the shared branch into the task's branch,
    /// resolves these files and opens a round of the resolution.
    HandBack { paths: Vec<ProjectPath> },
}

/// What approving a task worked under `branches` does, from the trial merge of its branch into the shared branch and
/// the worktrees that have the shared branch checked out (`holders`).
#[must_use]
pub fn merge_on_approval(
    branches: Branches,
    trial: &MergeTrial,
    holders: &[WorktreePath],
) -> ApprovalMerge {
    if branches == Branches::Shared {
        return ApprovalMerge::Nothing;
    }
    match trial {
        MergeTrial::Contained => ApprovalMerge::Nothing,
        MergeTrial::Conflicted { paths } => ApprovalMerge::HandBack {
            paths: paths.clone(),
        },
        MergeTrial::Clean { tree } => match holders.first() {
            Some(worktree) => ApprovalMerge::InWorktree(worktree.clone()),
            None => ApprovalMerge::MoveShared { tree: tree.clone() },
        },
    }
}

#[cfg(test)]
mod tests;
