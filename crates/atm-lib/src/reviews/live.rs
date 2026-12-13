//! Live reviews (§3.5): the working copy as a round, checkpoints, and an approval that covers a task.

use super::{
    Error, Kind, NewRound, Project, Result, Review, ReviewFilter, ReviewHeader, ReviewRef,
    ReviewStore, Reviews, RoundKind, Status, TASK_DIR, change_task_status, key_of_id, kind_of,
    naming, rounds, store, vcs,
};
use atm_common::TaskId;
use atm_common::task::NoteText;
use atm_vcs::Vcs;

mod watch;

/// Whether an approved live review covers a task's change now (§3.5): the review named the task, and the working
/// tree's diff against the review's base is the approved checkpoint's. The review, when one does.
///
/// # Errors
/// The reviews can't be read, or git fails.
pub fn live_approval_for(project: &Project, id: &TaskId) -> Result<Option<ReviewHeader>> {
    let key = key_of_id(project, id);
    let Some(vcs) = project.vcs() else {
        return Ok(None);
    };
    let reviews = store(project)?;
    // Every approved review, then those naming the task by any key it answers to (ATM-630): the store compares keys
    // as written, and a review written before the task's number moved names the old one
    let filter = ReviewFilter {
        statuses: vec![Status::Approved],
        task: None,
    };
    for header in naming(
        project,
        &*reviews,
        reviews.list_reviews(&filter)?,
        Some(&key),
    ) {
        let review = reviews.get_review(&header.reference)?;
        // Only a review whose last round is the working copy's covers it as it is now
        let Some((last, base)) = review.rounds.last().and_then(|last| match &last.kind {
            RoundKind::Working { base } => Some((last, base)),
            _ => None,
        }) else {
            continue;
        };
        let approved = reviews.round_diff(&header.id, last.number)?;
        let now = rounds::from_working(&vcs, base, &project.review_actor())?;
        if now.patch == approved {
            return Ok(Some(header));
        }
    }
    Ok(None)
}

/// A live review's working copy now (§3.5, ATM-576): the working tree against its base (its last checkpoint's), as a
/// round, when it differs from that checkpoint. None when it doesn't, or the review isn't live.
///
/// # Errors
/// The project isn't in git, the base is gone from this clone, or the store's.
pub fn working_now(project: &Project, review: &Review) -> Result<Option<NewRound>> {
    if review.header.status != Status::Live {
        return Ok(None);
    }
    let Some(last) = review.rounds.last() else {
        return Ok(None);
    };
    let RoundKind::Working { base } = &last.kind else {
        return Ok(None);
    };
    let vcs = rounds::repository(&vcs(project)?, last)?;
    let now = rounds::from_working(&vcs, base, &project.review_actor())?;
    if now.patch == store(project)?.round_diff(&review.header.id, last.number)? {
        return Ok(None);
    }
    Ok(Some(now))
}

/// Before a person's comment or approval on a live review (§3.5, ATM-576): the working copy as it is now made a
/// checkpoint, so what they saw is what it is anchored to and what is approved. The round to anchor to: the new
/// checkpoint, else the last round (nothing changed since it, or the review isn't live).
///
/// # Errors
/// No such review, the working copy can't be read, or the review's rules refuse the checkpoint.
pub fn checkpoint_now(project: &Project, reference: &ReviewRef) -> Result<u32> {
    let mut reviews = store(project)?;
    let review = reviews.get_review(reference)?;
    let last = review.rounds.last().map_or(1, |r| r.number);
    match working_now(project, &review)? {
        Some(now) => Reviews::new(&mut reviews).checkpoint(reference, now),
        None => Ok(last),
    }
}

/// Be told when the project's working copy changes in a way a live review shows (ATM-607), until the subscription is
/// dropped: a settled burst of changes in its folder that touches a file git doesn't ignore, outside `.git/` and atm's
/// task folder (never part of a review). `on_change` runs on the watcher's thread.
///
/// # Errors
/// The project isn't in git (reviews are of changes in git), or its folder can't be watched.
pub fn subscribe_working_copy(
    project: &Project,
    on_change: atm_db::subscription::OnChange,
) -> Result<atm_db::subscription::Subscription> {
    let vcs = vcs(project)?;
    // Watched by the adapter, run by the integration tests on a real repository
    project
        .root()
        .ok_or_else(|| Error::failed("this project has no folder to watch"))
        .and_then(|root| watch::working_copy(vcs, root, on_change))
}

/// Whether a burst of changes to `paths` in the working copy at `root` is one a live review shows: a file git doesn't
/// ignore among those it could show ([`reviewable`]).
pub(super) fn shows_change(
    vcs: &Vcs,
    root: &std::path::Path,
    paths: &[std::path::PathBuf],
) -> bool {
    vcs.any_not_ignored(&reviewable(root, paths))
}

/// The paths among `paths` (changed in the working copy at `root`) a review could show, as the project names them:
/// none outside `root`, in `.git/` or in atm's task folder.
pub(super) fn reviewable(
    root: &std::path::Path,
    paths: &[std::path::PathBuf],
) -> Vec<atm_common::ProjectPath> {
    paths
        .iter()
        .filter_map(|path| {
            let rel = path.strip_prefix(root).ok()?;
            let first = rel.components().next()?.as_os_str();
            if first == ".git" || first == TASK_DIR {
                return None;
            }
            atm_common::ProjectPath::parse(&rel.to_string_lossy().replace('\\', "/")).ok()
        })
        .collect()
}

/// A task in progress whose change an approved live review covers: put in review and approved, its note naming the
/// review, so it can be done with no other review (§3.5). None when no live review covers it as it is now.
///
/// # Errors
/// The reviews can't be read, git fails, or the task can't change status.
pub fn apply_live_approval(project: &mut Project, id: &TaskId) -> Result<Option<ReviewHeader>> {
    let Some(header) = live_approval_for(project, id)? else {
        return Ok(None);
    };
    if kind_of(project, id)?.is_some_and(|(kind, _)| kind == Kind::Active) {
        let note = NoteText::try_from(format!("approved in the live review {}", header.reference))?;
        let moves = crate::lifecycle::live_approval(&note);
        // Both moves tried first (ATM-712): never in review without the approval
        crate::lifecycle::check_live_approval(project, id, &moves)?;
        for change in &moves {
            change_task_status(project, change, id, None)?;
        }
    }
    Ok(Some(header))
}

#[cfg(test)]
mod tests;
