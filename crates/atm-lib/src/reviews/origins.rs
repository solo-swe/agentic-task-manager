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
    // A live review's comment, made on no round, is anchored on the working copy ([`on_working_copy`])
    let Some(round) = anchor
        .round
        .and_then(|made_on| review.rounds.iter().find(|r| r.number == made_on))
    else {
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

/// A live review's comment (`anchor`, made on no round) as it lands on the working copy against `review`'s baseline
/// (ADR-018 §4.7, C12): on lines of the working copy, its first line's blame origin when it is committed already,
/// otherwise none (`Live`: its path, first line and the line's text); on the old side, lines of the baseline, their
/// origin there. Its quote is the lines as they are, what it is found by at the commit that takes it in and shown with
/// once they are gone. On a whole file or the review, as it is.
///
/// # Errors
/// The file isn't there (the working copy, or the baseline), or the lines aren't all in it; a review with no baseline
/// commented on its old side; version control's, when it can't blame the file.
pub fn on_working_copy(
    review: &Review,
    anchor: Anchor,
    vcs: &dyn VersionControl,
) -> Result<Anchor> {
    let (Some(path), Some((first, last))) = (&anchor.path, anchor.lines) else {
        return Ok(anchor);
    };
    let range = LineRange::new(LineNumber(first), LineNumber(last))
        .ok_or_else(|| Error::Invalid(format!("lines {first}-{last} don't run from line 1")))?;
    let path = ProjectPath::parse(path)?;
    let (at, snippet) = match anchor.side {
        Side::New => code_review::working_anchor_at(&path, range, vcs)?,
        Side::Old => {
            let baseline = review.header.baseline.clone().ok_or_else(|| {
                Error::Invalid(format!(
                    "{} has no baseline to comment on",
                    review.header.reference
                ))
            })?;
            let shown = FileVersion {
                commit: CommitId::new(baseline),
                path,
            };
            code_review::anchor_at(&shown, range, vcs)?
        }
    };
    let origin = match at {
        code_review::Anchor::Line(origin) => {
            NonZeroU32::new(origin.line.0).map(|line| BlameOrigin {
                commit: origin.commit,
                path: origin.path,
                line,
            })
        }
        _ => None,
    };
    Ok(Anchor {
        quote: Some(snippet.text().to_owned()),
        origin,
        ..anchor
    })
}

/// At commit `commit` atm made (ADR-018 §4.7): each live review's comment on lines of its working copy, with no blame
/// origin yet, whose first line the commit took in, anchored to that line there, so it is followed from it in every
/// later round; the number anchored. A line the commit didn't take in (left out, or discarded) is left as it was.
///
/// # Errors
/// The reviews can't be read or written; version control's, when it can't blame a file the commit has.
pub fn reanchor_live(
    store: &mut dyn super::ReviewStore,
    commit: &ObjectId,
    vcs: &dyn VersionControl,
) -> Result<usize> {
    let mut anchored = 0;
    let listed = store.list(&super::ReviewFilter::default())?;
    for review in listed.iter().map(atm_review::wire::review) {
        if review.header.status != super::Status::Live {
            continue;
        }
        for chain in &review.chains {
            if let Some(origin) = live_origin(&review, &chain.anchor, commit, vcs)? {
                store.set_anchor(&review.header.id, &chain.id, line_anchor(origin))?;
                anchored += 1;
            }
        }
    }
    Ok(anchored)
}

/// What recording a rewrite did: recorded it or found it recorded, and how many chains it moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct RewriteApplication {
    pub recording: atm_review::RewriteRecording,
    pub moved: usize,
}

/// Record history rewrite `rewrite` beside the reviews and apply it (ADR-018 §4.6): each chain whose blame origin is on
/// an old commit it maps, on a line it didn't change, is anchored to that line in the new commit. One recorded already
/// (by the hook, or another clone) stands, and nothing moves again.
///
/// # Errors
/// The reviews can't be read or written.
pub fn record_rewrite(
    store: &mut dyn super::ReviewStore,
    rewrite: &code_review::Rewrite,
) -> Result<RewriteApplication> {
    let recording = store.record_rewrite(rewrite)?;
    if recording == atm_review::RewriteRecording::AlreadyRecorded {
        return Ok(RewriteApplication {
            recording,
            moved: 0,
        });
    }
    let mut moved = 0;
    let listed = store.list(&super::ReviewFilter::default())?;
    for review in listed.iter().map(atm_review::wire::review) {
        for chain in &review.chains {
            let Some(origin) = &chain.anchor.origin else {
                continue;
            };
            let at = atm_vcs::LineOrigin {
                commit: origin.commit.clone(),
                path: origin.path.clone(),
                line: LineNumber(origin.line.get()),
            };
            if let Some(to) = rewrite.moved(&at)
                && to.line.0 != 0
            {
                store.set_anchor(&review.header.id, &chain.id, code_review::Anchor::Line(to))?;
                moved += 1;
            }
        }
    }
    Ok(RewriteApplication { recording, moved })
}

/// A chain anchored to the line `origin` names: followed from it in every later round.
fn line_anchor(origin: BlameOrigin) -> code_review::Anchor {
    code_review::Anchor::Line(atm_vcs::LineOrigin {
        commit: origin.commit,
        path: origin.path,
        line: LineNumber(origin.line.get()),
    })
}

/// The origin `commit` gives a comment on the working copy's lines (`anchor`, with none yet, on the new side of a
/// working round): the line of its file that `commit` put in and that holds its quote's first line, nearest to its
/// first line; none for any other anchor, or when the commit took no such line in.
fn live_origin(
    review: &Review,
    anchor: &Anchor,
    commit: &ObjectId,
    vcs: &dyn VersionControl,
) -> Result<Option<BlameOrigin>> {
    let (None, Side::New, Some(path), Some((first, _)), Some(quote)) = (
        &anchor.origin,
        anchor.side,
        &anchor.path,
        anchor.lines,
        &anchor.quote,
    ) else {
        return Ok(None);
    };
    // A live review's comment on the working copy: made on no round since ATM-1123, on a working round before
    let working = match anchor.round {
        // A live review is served with no rounds
        None => review.rounds.is_empty(),
        Some(made_on) => review.rounds.iter().any(|r| {
            r.number == made_on
                && matches!(r.kind, RoundKind::Working { .. })
                && r.submodule.is_none()
        }),
    };
    let Some(wanted) = quote.lines().map(str::trim).find(|l| !l.is_empty()) else {
        return Ok(None);
    };
    let at = CommitId::new(commit.clone()).rev();
    let (true, Some(text)) = (working, vcs.file_in(&at, path)) else {
        return Ok(None);
    };
    let path = ProjectPath::parse(path)?;
    let origins = vcs.line_origins(&at, &path)?;
    let line = text
        .lines()
        .zip(origins)
        .zip(1u32..)
        .filter(|((content, origin), _)| content.contains(wanted) && &origin.commit == commit)
        .map(|(_, n)| n)
        .min_by_key(|n| n.abs_diff(first));
    Ok(line.and_then(NonZeroU32::new).map(|line| BlameOrigin {
        commit: commit.clone(),
        path,
        line,
    }))
}

/// The commit a round shows a side at: its end for the new side, where it starts for the old; none for a round that
/// ends at no commit, or a commit atm can't read as one.
pub(super) fn shown_at(review: &Review, round: &Round, side: Side) -> Option<ObjectId> {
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
