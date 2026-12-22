//! `atm status` (ATM-1145): where the project stands, short. The active sprint and how far it is, the project's
//! progress, and the tasks in progress, in review and blocked: the long report's lists ([`status_report`]), each
//! review read for whom it waits on.

use atm_common::review::{Actor, ReviewRef};
use atm_common::{BlockedOn, Kind, Result, SprintId, Task, TaskId, Vocabulary};
use serde::Serialize;

use super::{OtherCopy, WorkInProgress, status_report};
use crate::project::Project;
use crate::query::Filters;

/// How many tasks are done of those not skipped, and how many were skipped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub done: usize,
    /// The tasks but the skipped.
    pub tasks: usize,
    pub skipped: usize,
}

/// The active sprint, and how far it is: its tasks by where they stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SprintGlance {
    pub id: SprintId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// Its due date, as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    #[serde(flatten)]
    pub progress: Progress,
    pub todo: usize,
    pub in_progress: usize,
    pub in_review: usize,
    pub blocked: usize,
}

/// A task in review, its review and whom it waits on: the review's reviewers, or, with none named, anyone but its
/// author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewWait {
    pub id: Option<TaskId>,
    pub name: String,
    #[serde(flatten)]
    pub elsewhere: Option<OtherCopy>,
    pub review: Option<ReviewRef>,
    pub reviewers: Vec<Actor>,
    pub author: Option<Actor>,
}

/// A blocked task, on whom, and its first question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BlockWait {
    pub id: Option<TaskId>,
    pub name: String,
    #[serde(flatten)]
    pub elsewhere: Option<OtherCopy>,
    pub waiting_on: Option<BlockedOn>,
    pub question: Option<String>,
}

/// What `atm status` shows, and its `--json` prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Glance {
    pub sprint: Option<SprintGlance>,
    pub project: Progress,
    pub in_progress: Vec<WorkInProgress>,
    pub in_review: Vec<ReviewWait>,
    pub blocked: Vec<BlockWait>,
    /// The open reviews no one listens to (ATM-1157), by number: nothing acts on them until someone takes them over.
    pub unlistened: Vec<ReviewRef>,
}

/// `tasks`' progress: done, not skipped, skipped.
fn progress_of(vocab: &Vocabulary, tasks: &[&Task]) -> Progress {
    let count = |kind: Kind| tasks.iter().filter(|t| t.kind(vocab) == Some(kind)).count();
    let skipped = count(Kind::Skipped);
    Progress {
        done: count(Kind::Done),
        tasks: tasks.len() - skipped,
        skipped,
    }
}

fn sprint_of(vocab: &Vocabulary, all: &[&Task]) -> Option<SprintGlance> {
    let active = vocab.active_sprint()?;
    let tasks: Vec<&Task> = all
        .iter()
        .copied()
        .filter(|t| vocab.sprint_id_of(t) == Some(active.id()))
        .collect();
    let count = |kind: Kind| tasks.iter().filter(|t| t.kind(vocab) == Some(kind)).count();
    Some(SprintGlance {
        id: active.id().clone(),
        goal: active.goal().filter(|g| !g.is_empty()).map(String::from),
        due: active.due().map(ToString::to_string),
        progress: progress_of(vocab, &tasks),
        todo: count(Kind::Todo),
        in_progress: count(Kind::Active),
        in_review: count(Kind::Review),
        blocked: count(Kind::Blocked),
    })
}

/// `atm status`: where the project stands, its whole task data (no scope).
///
/// # Errors
/// Task data that can't be read; a review store that can't be read while a task is in review.
pub fn glance(project: &Project) -> Result<Glance> {
    let report = status_report(project, &Filters::default())?.report;
    let store = project.store();
    let vocab = store.vocabulary()?;
    let all = store.list_tasks()?;
    // The reviews read only when a task waits on one
    let listed = if report.in_review.iter().any(|r| r.review.is_some()) {
        crate::reviews::store(project)?.list(&crate::reviews::ReviewFilter::default())?
    } else {
        Vec::new()
    };
    let in_review = report
        .in_review
        .into_iter()
        .map(|r| {
            let data = r.review.as_ref().and_then(|reference| {
                listed
                    .iter()
                    .find(|l| l.identity().reference == *reference)
                    .map(crate::reviews::ReviewModel::data)
            });
            ReviewWait {
                id: r.id,
                name: r.name,
                elsewhere: r.elsewhere,
                reviewers: data.map(|d| d.reviewers.clone()).unwrap_or_default(),
                author: data.and_then(|d| d.author.clone()),
                review: r.review,
            }
        })
        .collect();
    let blocked = report
        .blocked
        .into_iter()
        .map(|b| BlockWait {
            id: b.id,
            name: b.name,
            elsewhere: b.elsewhere,
            waiting_on: b.waiting_on,
            question: b.questions.first().map(ToString::to_string),
        })
        .collect();
    Ok(Glance {
        sprint: sprint_of(vocab, &all),
        project: progress_of(vocab, &all),
        in_progress: report.in_progress,
        in_review,
        blocked,
        // Reviews that can't be read here name none: the glance is about the tasks first
        unlistened: crate::review_listen::unlistened(project)
            .map(|found| crate::review_listen::references(&found))
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests;
