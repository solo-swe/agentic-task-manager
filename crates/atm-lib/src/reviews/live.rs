//! Live reviews (§3.5): the working copy as a round, and checkpoints. A live review is commented on and closed, never
//! approved, and never finishes a task (ATM-1123).

use super::{
    Error, NewRound, Project, Result, Review, ReviewRef, ReviewStore, Reviews, RoundKind, Status,
    TASK_DIR, rounds, store, vcs,
};
use atm_vcs::Vcs;

mod watch;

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

/// Before a person's comment on a live review (§3.5, ATM-576): the working copy as it is now made a checkpoint, so
/// what they saw is what it is anchored to. The round to anchor to: the new checkpoint, else the last round (nothing
/// changed since it, or the review isn't live).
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

#[cfg(test)]
mod tests;
