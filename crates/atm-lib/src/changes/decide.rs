//! A person's decision on a task in review (`atm task review approve|request-changes|reject`, and `atm task state` with
//! them; docs/task-review-state-machine.md §6.2, hole 2 of §6.3, ATM-967): with a code review waiting on the task, the
//! decision is that review's, made through it with its rules (who decides, every comment resolved), and the review
//! moves its tasks; without one, it is the task's own. Otherwise the task decided and its review left waiting, the two
//! disagreeing, which is how reviews were left open with their tasks long done.

use atm_common::task::NoteText;
use atm_common::{Error, Kind, Result, TaskId};

use super::{StatusChange, change_task_status};
use crate::project::Project;
use crate::reviews::{self, ReviewHeader, ReviewRef, ReviewStore, Verdict};
use crate::state::StatusCommand;

/// Where a task's decision was made.
#[derive(Debug)]
pub enum TaskDecision {
    /// On the task itself: no code review waits on it.
    OnTask(Box<StatusChange>),
    /// In the code review that waits on it, as it is now; the review moved its tasks.
    InReview(Box<ReviewHeader>),
}

/// `change` (a decision, or any other status command, which goes to the task as it is) on task `id`. A decision on a
/// task in review with one code review waiting on it (waiting, live or sent back) is that review's: approving and
/// asking for changes submit it, with the note or reason as its words; rejecting closes it and rejects its tasks, with
/// the reason as the closing's. `status` picks among the task's own statuses, so it is for a decision on the task only.
///
/// # Errors
/// Several reviews waiting on the task (which one decides is the person's to say), `status` with a decision a review
/// makes, what the review's rules refuse (its author deciding, comments open), or what the task's table refuses.
pub fn decide_task(
    project: &mut Project,
    change: &StatusCommand,
    id: &TaskId,
    status: Option<&str>,
) -> Result<TaskDecision> {
    let decision = ReviewDecision::of(change);
    // Only a task in review is decided; one in any other kind is refused by its own table, as before
    let in_review = reviews::kind_of(project, id)?.is_some_and(|(kind, _)| kind == Kind::Review);
    let awaited = match decision {
        Some(decision) if in_review => Some((decision, reviews::awaited_reviews(project, id)?)),
        _ => None,
    };
    let Some((decision, awaited)) = awaited.filter(|(_, reviews)| !reviews.is_empty()) else {
        return change_task_status(project, change, id, status)
            .map(|change| TaskDecision::OnTask(Box::new(change)));
    };
    let key = reviews::key_of_id(project, id);
    let review = match awaited.as_slice() {
        [review] => review.clone(),
        several => {
            // Oldest first (the reviews are listed newest first)
            let names: Vec<&str> = several.iter().rev().map(|r| r.0.as_str()).collect();
            return Err(Error::Refused(format!(
                "{key} waits on {}: decide it in the one you mean (`atm review submit CR-N --approve` or \
                 `--request-changes`, `atm review close CR-N --reject-tasks`)",
                names.join(" and ")
            )));
        }
    };
    if status.is_some() {
        return Err(Error::Invalid(format!(
            "--status picks the task's own status: {key}'s decision is {}'s, which moves its tasks",
            review.0
        )));
    }
    decision.made_in(project, &review)?;
    Ok(TaskDecision::InReview(Box::new(atm_review::wire::header(
        &reviews::store(project)?.review(&review)?,
    ))))
}

/// A status command that decides a task in review, with its words: what a code review waiting on the task makes.
#[derive(Debug, Clone, Copy)]
enum ReviewDecision<'a> {
    Approve(Option<&'a str>),
    RequestChanges(&'a str),
    Reject(&'a str),
}

impl<'a> ReviewDecision<'a> {
    /// The decision `change` is; none for another status command.
    fn of(change: &'a StatusCommand) -> Option<Self> {
        match change {
            StatusCommand::Approve { note } => {
                Some(Self::Approve(note.as_ref().map(NoteText::as_str)))
            }
            StatusCommand::RequestChanges { reason } => Some(Self::RequestChanges(reason.as_str())),
            StatusCommand::Reject { reason } => Some(Self::Reject(reason.as_str())),
            _ => None,
        }
    }

    /// Made in `review`, by its rules: approving and asking for changes submit it, rejecting closes it and rejects
    /// its tasks.
    fn made_in(self, project: &mut Project, review: &ReviewRef) -> Result<()> {
        match self {
            Self::Approve(note) => reviews::submit(project, review, Verdict::Approve, note, None),
            Self::RequestChanges(reason) => {
                reviews::submit(project, review, Verdict::RequestChanges, Some(reason), None)
            }
            Self::Reject(reason) => reviews::close(project, review, reason, true),
        }
    }
}

#[cfg(test)]
mod tests;
