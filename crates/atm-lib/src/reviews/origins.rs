//! A comment's blame origin as it lands (ADR-018 §4.4, ATM-1130): the commit the page shows its lines at (the round's
//! commit, or where the round starts for a line on the old side), and the first line's origin there, which finds the
//! chain again in any later round. A comment on a round that ends at no commit (the working copy, files as they are),
//! on a whole file or on the review has none, and is placed as it always was.

use std::num::NonZeroU32;

use atm_common::review::BlameOrigin;
use atm_common::{Error, ObjectId, ProjectPath, Result};
use atm_review::code_review::{self, CommitId, FileVersion};
use atm_vcs::{LineNumber, LineRange, VersionControl};

use super::{Anchor, Review, Round, RoundKind, Side};

/// The blame origin of `anchor`'s first line in `review`, as `vcs` blames it; none where the anchor has no lines of a
/// committed file, its commit isn't in this clone, or its quote isn't on the lines it names (a selection version
/// control's lines don't hold): placed by its round, lines and quote, as before.
///
/// # Errors
/// The commit hasn't the file, or the lines aren't all in it; version control's, when it can't blame the file.
pub fn blame_origin(
    review: &Review,
    anchor: &Anchor,
    vcs: &dyn VersionControl,
) -> Result<Option<BlameOrigin>> {
    let (Some(path), Some((first, last))) = (&anchor.path, anchor.lines) else {
        return Ok(None);
    };
    let Some(round) = review.rounds.iter().find(|r| r.number == anchor.round) else {
        return Ok(None);
    };
    let Some(commit) = shown_at(review, round, anchor.side) else {
        return Ok(None);
    };
    let range = LineRange::new(LineNumber(first), LineNumber(last))
        .ok_or_else(|| Error::Invalid(format!("lines {first}-{last} don't run from line 1")))?;
    let shown = FileVersion {
        commit: CommitId::new(commit),
        path: ProjectPath::parse(path)?,
    };
    // A submodule's round is of the submodule's commits, blamed in its own repository
    let submodule = round
        .submodule
        .as_deref()
        .map(|folder| {
            vcs.submodule_at(folder).ok_or_else(|| {
                Error::Invalid(format!("the submodule {folder} isn't checked out here"))
            })
        })
        .transpose()?;
    let vcs: &dyn VersionControl = submodule.as_deref().unwrap_or(vcs);
    // A commit this clone hasn't (a review folder from another clone, not fetched): nothing to blame, placed as before
    if vcs.resolve(&shown.commit.rev()).is_none() {
        return Ok(None);
    }
    let (code_review::Anchor::Line(origin), snippet) = code_review::anchor_at(&shown, range, vcs)?
    else {
        return Ok(None);
    };
    if anchor
        .quote
        .as_deref()
        .is_some_and(|quote| !on_lines(quote, snippet.text()))
    {
        return Ok(None);
    }
    Ok(NonZeroU32::new(origin.line.0).map(|line| BlameOrigin {
        commit: origin.commit,
        path: origin.path,
        line,
    }))
}

/// The commit a round shows a side at: its end for the new side, where it starts for the old; none for a round that
/// ends at no commit, or a commit atm can't read as one.
fn shown_at(review: &Review, round: &Round, side: Side) -> Option<ObjectId> {
    let commit = match (side, &round.kind) {
        (_, RoundKind::Files) | (Side::New, RoundKind::Working { .. }) => None,
        (Side::New, kind) => kind.end_commit().map(str::to_owned),
        (
            Side::Old,
            RoundKind::Range { base, .. }
            | RoundKind::Commits { base, .. }
            | RoundKind::Working { base },
        ) => Some(base.clone()),
        // A commit round starts where the round before ended, round 1 at the review's baseline
        (Side::Old, RoundKind::Commit { .. }) => match round.number.checked_sub(1) {
            Some(before) if before > 0 => review
                .rounds
                .iter()
                .find(|r| r.number == before)
                .and_then(|r| r.kind.end_commit())
                .map(str::to_owned),
            _ => review.header.baseline.as_ref().map(ToString::to_string),
        },
    };
    commit.and_then(|c| ObjectId::parse(&c).ok())
}

/// Whether a comment's quote is on the lines it names: its first non-blank line, spaces at the ends aside, is in one
/// of them (a selection in the rendered view quotes part of a line).
fn on_lines(quote: &str, lines: &str) -> bool {
    let Some(wanted) = quote.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return true;
    };
    lines.lines().any(|line| line.contains(wanted))
}

#[cfg(test)]
mod tests;
