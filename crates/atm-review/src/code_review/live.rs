//! A live review (ADR-018 §3, §4.7): the working copy against a baseline the reviewer may change, its chains anchored
//! to lines not committed yet. When a commit takes such a line in, its chain is anchored to it there, as every
//! committed line is, so it is found again in every later commit.

use atm_common::Result;
use atm_vcs::{LineNumber, LineRange, VersionControl};

use super::{
    Anchor, Chain, CommitId, FileVersion, LivePosition, ReviewData, ReviewIdentity, anchor_at,
};

/// The working copy under review against `baseline`, with its chains. No rounds, no task, no approval: it ends by
/// being closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveReview {
    pub identity: ReviewIdentity,
    pub data: ReviewData,
    pub baseline: CommitId,
    pub chains: Vec<Chain>,
}

impl LiveReview {
    /// The baseline moved to `baseline`: what the working copy is shown against. Its chains' anchors stay as they
    /// are, a live line's being in the working copy and a committed line's in its commit.
    pub fn rebase_on(&mut self, baseline: CommitId) {
        self.baseline = baseline;
    }
}

/// At a commit atm made: each live chain whose line the commit took in is anchored to it there, the line of the file
/// with the same text that the commit put in, nearest to where the working copy had it. A line the commit didn't
/// take in (left out of it, or discarded) stays live.
///
/// # Errors
/// Version control's, when it can't blame a file the commit has.
pub fn reanchor_live(
    review: &mut LiveReview,
    commit: &CommitId,
    vcs: &dyn VersionControl,
) -> Result<()> {
    for chain in &mut review.chains {
        if let Anchor::Live(at) = &chain.place.anchor
            && let Some(range) = line_taken_in(at, commit, vcs)?
        {
            let shown = FileVersion {
                commit: commit.clone(),
                path: at.path.clone(),
            };
            chain.place.anchor = anchor_at(&shown, range, vcs)?.0;
        }
    }
    Ok(())
}

/// The line of `at`'s file in `commit` that is `at`'s line taken in by it: one `commit` put there, its text `at`'s,
/// the nearest to `at`'s number, as the one line to anchor at; none when the commit hasn't the file or put no such
/// line in it.
fn line_taken_in(
    at: &LivePosition,
    commit: &CommitId,
    vcs: &dyn VersionControl,
) -> Result<Option<LineRange>> {
    let Some(text) = vcs.file_in(&commit.rev(), at.path.as_str()) else {
        return Ok(None);
    };
    let origins = vcs.line_origins(&commit.rev(), &at.path)?;
    Ok(text
        .lines()
        .zip(origins)
        .zip(1u32..)
        .filter(|((content, origin), _)| {
            *content == at.content && &origin.commit == commit.object()
        })
        .map(|(_, n)| LineNumber(n))
        .min_by_key(|n| n.0.abs_diff(at.line.0))
        .and_then(|line| LineRange::new(line, line)))
}

#[cfg(test)]
mod tests;
