//! An approval that counts until a new commit on the task (ATM-1112, docs/code-reviews-analysis.md §3.5): the task's
//! latest review, approved, keeps its approval while nothing lands on the task that the review didn't see, as GitHub
//! dismisses an approval only on a new push. While it counts, the task is done from where it is.

use super::{
    Error, Kind, Project, Result, Review, ReviewFilter, ReviewRef, RoundKind, Status,
    change_task_status, key_of_id, kind_of, naming, rounds, store,
};
use atm_common::task::NoteText;
use atm_common::{ReviewState, TaskId};
use atm_review::rounds::RoundDiffs;
use atm_vcs::{Rev, Vcs};

/// The approval of a task's latest review (the newest review naming it), when that review is approved: by that review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskApproval {
    /// Nothing landed on the task since that the review didn't see: it counts.
    Current(ReviewRef),
    /// The task moved on since: for rounds of commits, a commit recorded on the task (`atm vcs commit`) that none of
    /// its rounds holds; for rounds of the working copy or of files, those files no longer what was approved. It needs
    /// a new round.
    Stale(ReviewRef),
}

/// Task `id`'s approval: its latest review's, when that one is approved. None when it has no review, or its latest
/// isn't approved (waiting, sent back, closed: a later review takes an earlier approval's place).
///
/// # Errors
/// The reviews can't be read, or git fails.
pub fn approval_of(project: &Project, id: &TaskId) -> Result<Option<TaskApproval>> {
    let key = key_of_id(project, id);
    let reviews = store(project)?;
    let latest = naming(
        project,
        &*reviews,
        reviews.list(&ReviewFilter::default())?,
        Some(&key),
    )
    .into_iter()
    .next();
    let Some(latest) = latest.filter(|r| r.data().status == Status::Approved) else {
        return Ok(None);
    };
    let reference = latest.identity().reference.clone();
    let review = super::served(project, &latest);
    // A live review's approval (its last round the working copy's), from an atm before ATM-1123: it finishes no task
    if let Some(RoundKind::Working { .. }) = review.rounds.last().map(|last| &last.kind) {
        return Ok(None);
    }
    let (Some(last), Some(vcs)) = (
        review.rounds.last(),
        project.vcs().filter(|v| v.in_repository()),
    ) else {
        return Ok(Some(TaskApproval::Current(reference)));
    };
    let repo = rounds::repository(&vcs, last)?;
    // Rounds of files: those files still what was approved; rounds of commits: no commit on the task they don't hold
    let current = if last.kind == RoundKind::Files {
        let paths = last
            .files
            .iter()
            .map(|f| atm_common::ProjectPath::parse(&f.path))
            .collect::<Result<Vec<_>>>()?;
        rounds::from_files(&repo, &paths, &project.review_actor())?.patch
            == latest.diff_of(last.number)?
    } else {
        let recorded = project
            .store()
            .get_task(id)?
            .and_then(|t| t.commit().map(ToString::to_string));
        recorded.is_none_or(|sha| reviewed(&repo, &review, &sha))
    };
    Ok(Some(if current {
        TaskApproval::Current(reference)
    } else {
        TaskApproval::Stale(reference)
    }))
}

/// Whether commit `sha` is one `review`'s rounds of commits hold: a range's or a commit round's head or a commit in
/// it (a commit round's from where the round before ended, or its baseline), or one of a round of own commits'.
fn reviewed(repo: &Vcs, review: &Review, sha: &str) -> bool {
    let same = |other: &str| other.starts_with(sha) || sha.starts_with(other);
    let holds = |base: &str, head: &str| {
        same(head)
            || Rev::new(base)
                .and_then(|b| Ok((b, Rev::new(head)?)))
                .and_then(|(b, h)| repo.commits_between(&b, &h))
                .is_ok_and(|commits| commits.iter().any(|(c, _)| same(c.as_ref())))
    };
    // Where the next commit round starts: the review's baseline for its first, then where in history the round before
    // is (a working tree's round: the commit its change is on)
    let mut before: Option<&str> = review
        .header
        .baseline
        .as_ref()
        .map(atm_common::ObjectId::as_str);
    review.rounds.iter().any(|round| {
        let held = match &round.kind {
            RoundKind::Range { base, head } => holds(base, head),
            RoundKind::Commit { commit, .. } => {
                before.map_or_else(|| same(commit), |start| holds(start, commit))
            }
            RoundKind::Commits { head, commits, .. } => {
                same(head) || commits.iter().any(|c| same(c))
            }
            RoundKind::Working { .. } | RoundKind::Files => false,
        };
        before = round.kind.history_point();
        held
    })
}

/// Before task `id` is done: its approval applied where it is. A current one, from in progress, or from to do by a
/// person (a claim given back, CMD-639), puts it in review and approves it first, its notes naming the review. A stale
/// one on a task approved in review refuses an agent's done (a person decides as they see fit). The review it was
/// approved in, when that moved the task.
///
/// # Errors
/// `Refused` for an agent's done on a stale approval; the reviews can't be read, git fails, or the task can't change
/// status.
pub fn apply_approval(project: &mut Project, id: &TaskId) -> Result<Option<ReviewRef>> {
    let Some((kind, state)) = kind_of(project, id)? else {
        return Ok(None);
    };
    let by_person = !project.review_actor().is_agent();
    match approval_of(project, id)? {
        Some(TaskApproval::Current(reference))
            if kind == Kind::Active || (kind == Kind::Todo && by_person) =>
        {
            let note = NoteText::try_from(format!("approved in {reference}"))?;
            let moves = crate::lifecycle::standing_approval(&note);
            // Both moves tried first (ATM-712): never in review without the approval
            crate::lifecycle::check_standing_approval(project, id, &moves)?;
            for change in &moves {
                change_task_status(project, change, id, None)?;
            }
            Ok(Some(reference))
        }
        Some(TaskApproval::Stale(reference))
            if kind == Kind::Review && state == Some(ReviewState::Approved) && !by_person =>
        {
            let key = key_of_id(project, id);
            Err(Error::Refused(format!(
                "{key}'s approval in {reference} is stale: a commit landed on it since. Add a round (atm review round \
                 {reference} …)"
            )))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests;
