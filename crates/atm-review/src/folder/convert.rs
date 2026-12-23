//! The folder store's converter (CR-520 c15): a review folder as atm wrote it before ADR-018's model, read into that
//! model once, by `atm db migrate`, so the store reads one format from then on.
//!
//! - **Rounds** (c13): a range's or a commit round's head is a commit; working-copy changes, picked commits and files
//!   reviewed whole are the change each stored, on the commit it was taken against (on no files, for files reviewed
//!   whole). A round of picked commits stored its change from the round before, which may be such a change itself: it
//!   is taken on its own base commit instead, so every stored change is on a commit. What git can't rebuild of a stored
//!   change (a binary file, listed without its content) is left out of it.
//! - **Anchors** (c16): a line is anchored to where blame puts it in its round's commit, the new side's, or the old
//!   side's (where the round starts); a line of a round that named no commit stays live, by its text, as a live
//!   review's line not committed yet does. A whole file is the file at that commit, or as first committed. Nothing is
//!   dropped: a line blame can't place stays live by its quote.
//! - **Chains:** a chain is one first comment, its replies and one resolution. An old chain's every top-level comment
//!   with its replies, nested any depth, becomes a chain of its own at the same anchor, the second `t4-2`, and so on;
//!   its replies oldest first. A resolved box's resolution is who checked it and when, as the folder's history says
//!   (the caller reads it), else the review files' last commit.
//! - **Tasks** (c8): every task an old review named is a task it covers.

use std::collections::{BTreeMap, HashMap};

use atm_common::review::{
    Anchor as OldAnchor, Chain as OldChain, ChainId, Comment as OldComment, CommentId, Patch,
    Review, Round as OldRound, RoundKind, Side, Status,
};
use atm_common::{Error, ObjectId, ProjectPath, Result};
use atm_vcs::{LineNumber, LineOrigin, Rev, VersionControl};

use crate::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, CodeVersion, Comment, CommentContent, CommentKind,
    CommentState, CommitCodeVersion, CommitId, DiffCodeVersion, FileVersion, LivePosition,
    LiveReview, Markdown, Resolution, ReviewData, ReviewIdentity, ReviewModel, ReviewTitle, Round,
    RoundContent, RoundNumber, Snippet, VersionTree,
};

/// An old review folder, read, with what converting it needs from beyond its files.
#[derive(Debug, Clone)]
pub struct LegacyReview {
    pub review: Review,
    /// Each round's stored diff (`rounds/N.diff`), by round number.
    pub diffs: BTreeMap<u32, Patch>,
    /// Who checked each top-level comment's resolved box, and when, by its ID, as the folder's history says.
    pub resolutions: HashMap<CommentId, Resolution>,
    /// The resolution of a box whose checking the history doesn't tell: the review files' last commit's.
    pub fallback: Resolution,
}

/// `legacy` in ADR-018's model, its lines blamed in `vcs`.
///
/// # Errors
/// `Refused`, naming the review, when it can't be: no baseline to start from (a live review without one, a review of
/// commit rounds that didn't record it), rounds of two repositories, a round's stored diff missing or not applying
/// where it was taken, or rounds not numbered from 1.
pub fn convert(legacy: &LegacyReview, vcs: &dyn VersionControl) -> Result<ReviewModel> {
    let review = &legacy.review;
    let header = &review.header;
    let identity = ReviewIdentity {
        id: header.id.clone(),
        number: header.number,
        reference: header.reference.clone(),
    };
    let data = ReviewData {
        title: ReviewTitle::new(header.title.clone()),
        summary: Markdown::new(review.summary.clone()),
        status: header.status,
        author: header.author.clone(),
        worker: header.worker.clone(),
        reviewers: header.reviewers.clone(),
        created: header.created,
        updated: header.updated,
    };
    if header.status == Status::Live {
        let baseline = header
            .baseline
            .clone()
            .map(CommitId::new)
            .ok_or_else(|| refused(review, "a live review with no baseline"))?;
        let chains = review
            .chains
            .iter()
            .flat_map(|chain| {
                split(
                    chain,
                    &live_anchor(&chain.anchor, &baseline),
                    RoundNumber::FIRST,
                    legacy,
                )
            })
            .collect();
        return Ok(ReviewModel::Live(LiveReview {
            identity,
            data,
            baseline,
            chains,
        }));
    }
    let mut code =
        CodeReview::starting_at(identity, data, header.tasks.clone(), baseline_of(review)?);
    code.submodule = submodule_of(review)?;
    for old in &review.rounds {
        let number =
            RoundNumber::new(old.number).ok_or_else(|| refused(review, "a round numbered 0"))?;
        let start = match number.previous() {
            None => code.baseline().boxed(),
            Some(before) => code.round(before)?.content.version.clone(),
        };
        let version = version_of(legacy, old, &*start, vcs)?;
        code.restore_round(Round {
            content: RoundContent {
                number,
                version,
                note: Markdown::new(old.note.clone().unwrap_or_default()),
                by: old.by.clone(),
            },
            at: old.at,
        })?;
    }
    let mut trees = SideTrees::new(vcs);
    let mut chains = Vec::new();
    for chain in &review.chains {
        let made_in = made_in(&code, chain);
        let anchor = code_anchor(&chain.anchor, made_in, &code, &mut trees, vcs);
        chains.extend(split(chain, &anchor, made_in, legacy));
    }
    for chain in chains {
        code.add_chain(chain)?;
    }
    Ok(ReviewModel::Code(code))
}

fn refused(review: &Review, what: &str) -> Error {
    Error::Refused(format!(
        "{} can't be converted: {what}",
        review.header.reference
    ))
}

fn commit_of(review: &Review, id: &str) -> Result<CommitId> {
    ObjectId::parse(id)
        .map(CommitId::new)
        .map_err(|_| refused(review, &format!("{id:?} isn't a commit's full ID")))
}

/// Where its work starts: the baseline it recorded, else where its first round started (no files, for files reviewed
/// whole).
fn baseline_of(review: &Review) -> Result<Box<dyn CodeVersion>> {
    if let Some(baseline) = &review.header.baseline {
        return Ok(Box::new(CommitCodeVersion {
            commit: CommitId::new(baseline.clone()),
        }));
    }
    match review.rounds.first().map(|r| &r.kind) {
        Some(
            RoundKind::Range { base, .. }
            | RoundKind::Commits { base, .. }
            | RoundKind::Working { base },
        ) => Ok(Box::new(CommitCodeVersion {
            commit: commit_of(review, base)?,
        })),
        Some(RoundKind::Files) => Ok(Box::new(DiffCodeVersion {
            base: None,
            patch: Patch::default(),
        })),
        Some(RoundKind::Commit { .. }) => Err(refused(
            review,
            "its rounds are commits, but it recorded no baseline",
        )),
        None => Err(refused(review, "no baseline and no round to start from")),
    }
}

/// The submodule its rounds' commits are in, one for all of them.
fn submodule_of(review: &Review) -> Result<Option<ProjectPath>> {
    let mut named = review.rounds.iter().map(|r| r.submodule.as_deref());
    let first = named.next().flatten();
    if named.any(|other| other != first) {
        return Err(refused(review, "its rounds are of two repositories"));
    }
    first
        .map(|folder| {
            ProjectPath::parse(folder)
                .map_err(|_| refused(review, &format!("its submodule {folder:?} isn't a path")))
        })
        .transpose()
}

/// The binary files commit `sha` changes (atm's task folder left out), as it changed its first parent.
fn binaries_changed(vcs: &dyn VersionControl, sha: &str) -> Result<Vec<String>> {
    let commit = Rev::new(sha)?;
    let parent = Rev::new(&format!("{sha}^"))?;
    Ok(vcs
        .diff_range(&parent, &commit, &[atm_common::TASK_DIR])?
        .files
        .into_iter()
        .filter(|f| f.binary)
        .map(|f| f.path)
        .collect())
}

/// The files an older atm's round of picked commits (ATM-786) made: the round before's with its change applied, each
/// binary file as the commit that changed it has it (ATM-1027: a stored change carries none).
fn picked_files(
    review: &Review,
    old: &OldRound,
    commits: &[String],
    (start, patch): (&dyn CodeVersion, &Patch),
    vcs: &dyn VersionControl,
) -> Result<Rev> {
    let changed = commits
        .iter()
        .map(|sha| Ok((commit_of(review, sha)?, binaries_changed(vcs, sha)?)))
        .collect::<Result<Vec<_>>>()?;
    let mut skip: Vec<String> = old
        .files
        .iter()
        .filter(|f| f.binary)
        .map(|f| f.path.clone())
        .collect();
    skip.extend(
        changed
            .iter()
            .flat_map(|(_, binary)| binary.iter().cloned()),
    );
    let before = start.tree(vcs)?;
    let mut made = Rev::of(&vcs.tree_after(Some(&before.rev()), &patch.0, &skip)?);
    for (commit, binary) in changed.iter().filter(|(_, binary)| !binary.is_empty()) {
        made = Rev::of(&vcs.tree_with(&made, &commit.rev(), binary)?);
    }
    Ok(made)
}

/// Round `old`'s version of the code, its round before's being `start`.
fn version_of(
    legacy: &LegacyReview,
    old: &OldRound,
    start: &dyn CodeVersion,
    vcs: &dyn VersionControl,
) -> Result<Box<dyn CodeVersion>> {
    let review = &legacy.review;
    let (number, kind) = (old.number, &old.kind);
    let stored = || -> Result<Patch> {
        let patch = legacy.diffs.get(&number).ok_or_else(|| {
            refused(
                review,
                &format!("round {number}'s diff (rounds/{number}.diff) is missing"),
            )
        })?;
        Ok(Patch(without_binaries(&patch.0)))
    };
    let version: Box<dyn CodeVersion> = match kind {
        RoundKind::Range { head, .. } => Box::new(CommitCodeVersion {
            commit: commit_of(review, head)?,
        }),
        RoundKind::Commit { commit, .. } => Box::new(CommitCodeVersion {
            commit: commit_of(review, commit)?,
        }),
        RoundKind::Working { base } => Box::new(DiffCodeVersion {
            base: Some(commit_of(review, base)?),
            patch: stored()?,
        }),
        RoundKind::Files => Box::new(DiffCodeVersion {
            base: None,
            patch: stored()?,
        }),
        // Its change was from the round before: taken again, whole, from the base to the files it made, so its binary
        // files are in it
        RoundKind::Commits { base, commits, .. } => {
            let base = commit_of(review, base)?;
            let made = picked_files(review, old, commits, (start, &stored()?), vcs)?;
            Box::new(DiffCodeVersion {
                patch: Patch(vcs.diff_trees_whole(&base.rev(), &made)?),
                base: Some(base),
            })
        }
    };
    // A stored change that doesn't rebuild its files can't be shown: refused now, not when it is first viewed
    version.tree(vcs).map_err(|e| {
        refused(
            review,
            &format!("round {number}'s stored diff doesn't apply where it was taken: {e}"),
        )
    })?;
    Ok(version)
}

/// `patch` without the files git listed as binary, whose content it never held.
pub(crate) fn without_binaries(patch: &str) -> String {
    let mut kept = String::with_capacity(patch.len());
    let mut section = String::new();
    let flush = |section: &mut String, kept: &mut String| {
        let binary = section
            .lines()
            .any(|l| l.starts_with("Binary files ") || l == "GIT binary patch");
        if !binary {
            kept.push_str(section);
        }
        section.clear();
    };
    for line in patch.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            flush(&mut section, &mut kept);
        }
        section.push_str(line);
    }
    flush(&mut section, &mut kept);
    kept
}

/// The round a chain was made in: the round its anchor names, or, for one that names none (a poke, a comment on the
/// review), the last round made before its first comment.
fn made_in(code: &CodeReview, chain: &OldChain) -> RoundNumber {
    let rounds = code.rounds();
    if let Some(n) = chain.anchor.round.and_then(RoundNumber::new)
        && rounds.iter().any(|r| r.content.number == n)
    {
        return n;
    }
    let at = chain.comments.first().map(|c| c.at);
    rounds
        .iter()
        .rev()
        .find(|r| at.is_none_or(|at| r.at <= at))
        .or_else(|| rounds.first())
        .map_or(RoundNumber::FIRST, |r| r.content.number)
}

/// Each round side's files as git holds them, made once each; none for one git can't make.
struct SideTrees<'a> {
    vcs: &'a dyn VersionControl,
    made: BTreeMap<(RoundNumber, bool), Option<VersionTree>>,
}

impl<'a> SideTrees<'a> {
    fn new(vcs: &'a dyn VersionControl) -> Self {
        Self {
            vcs,
            made: BTreeMap::new(),
        }
    }

    /// Round `n`'s files on `side`: its own for the new side, where it starts for the old.
    fn side(&mut self, code: &CodeReview, n: RoundNumber, side: Side) -> Option<VersionTree> {
        let new = side == Side::New;
        let vcs = self.vcs;
        self.made
            .entry((n, new))
            .or_insert_with(|| {
                let version = if new {
                    &*code.round(n).ok()?.content.version
                } else {
                    code.start_of(n).ok()?
                };
                version.tree(vcs).ok()
            })
            .clone()
    }
}

pub(crate) fn path_of(old: &OldAnchor) -> Option<ProjectPath> {
    old.path.as_deref().and_then(|p| ProjectPath::parse(p).ok())
}

/// The first line of the text a chain quoted: what a live line is found by.
pub(crate) fn quoted_line(old: &OldAnchor) -> String {
    old.quote
        .as_deref()
        .and_then(|q| q.lines().next())
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn origin_of(old: &OldAnchor) -> Option<LineOrigin> {
    old.origin.as_ref().map(|o| LineOrigin {
        commit: o.commit.clone(),
        path: o.path.clone(),
        line: LineNumber(o.line.get()),
    })
}

/// A code review's chain's anchor, made in round `made_in`.
fn code_anchor(
    old: &OldAnchor,
    made_in: RoundNumber,
    code: &CodeReview,
    trees: &mut SideTrees,
    vcs: &dyn VersionControl,
) -> Anchor {
    // A path that isn't one (a hand-edited file) can't be shown at a file: the review's, with its quote
    let Some(path) = path_of(old) else {
        return Anchor::Review;
    };
    if let Some(origin) = origin_of(old) {
        return Anchor::Line(origin);
    }
    let tree = trees.side(code, made_in, old.side);
    let Some((first, _)) = old.lines else {
        // The file as that side's commit has it, else as it was first committed; never committed, it is live
        let commit = tree
            .as_ref()
            .and_then(VersionTree::commit)
            .cloned()
            .or_else(|| vcs.first_commit_adding(path.as_str()).map(CommitId::new));
        return match commit {
            Some(commit) => Anchor::File(FileVersion { commit, path }),
            None => Anchor::Live(LivePosition {
                path,
                line: LineNumber(1),
                content: String::new(),
            }),
        };
    };
    let index = first.saturating_sub(1) as usize;
    let placed = match &tree {
        Some(VersionTree::Commit(commit)) => vcs
            .line_origins(&commit.rev(), &path)
            .ok()
            .and_then(|origins| origins.get(index).cloned())
            .map(Anchor::Line),
        Some(VersionTree::Tree(made)) => vcs
            .file_in(&Rev::of(made), path.as_str())
            .and_then(|text| text.lines().nth(index).map(str::to_owned))
            .map(|content| {
                Anchor::Live(LivePosition {
                    path: path.clone(),
                    line: LineNumber(first),
                    content,
                })
            }),
        None => None,
    };
    placed.unwrap_or_else(|| {
        Anchor::Live(LivePosition {
            content: quoted_line(old),
            path,
            line: LineNumber(first),
        })
    })
}

/// A live review's chain's anchor: a committed line by its origin, a line not committed yet by its text, a whole file
/// at the baseline.
fn live_anchor(old: &OldAnchor, baseline: &CommitId) -> Anchor {
    let Some(path) = path_of(old) else {
        return Anchor::Review;
    };
    if let Some(origin) = origin_of(old) {
        return Anchor::Line(origin);
    }
    match old.lines {
        Some((first, _)) => Anchor::Live(LivePosition {
            content: quoted_line(old),
            path,
            line: LineNumber(first),
        }),
        None => Anchor::File(FileVersion {
            commit: baseline.clone(),
            path,
        }),
    }
}

fn comment_of(old: &OldComment) -> Comment {
    Comment {
        content: CommentContent {
            id: old.id.clone(),
            kind: if old.poke {
                CommentKind::Poke
            } else {
                CommentKind::Remark
            },
            author: old.author.clone(),
            body: Markdown::new(old.body.clone()),
            state: CommentState::Published,
        },
        at: old.at,
    }
}

/// An old chain as chains of one first comment each, at `anchor`.
fn split(
    old: &OldChain,
    anchor: &Anchor,
    made_in: RoundNumber,
    legacy: &LegacyReview,
) -> Vec<Chain> {
    let snippet = old
        .anchor
        .quote
        .as_deref()
        .filter(|_| old.anchor.lines.is_some())
        .map(Snippet::new);
    old.comments
        .iter()
        .enumerate()
        .map(|(k, top)| {
            let mut replies: Vec<Comment> = top.all().skip(1).map(comment_of).collect();
            // Oldest first; a stable sort keeps the order they were written in for replies of the same time
            replies.sort_by_key(|c| c.at);
            let resolved = top.resolved == Some(true) && !top.poke;
            Chain {
                id: if k == 0 {
                    old.id.clone()
                } else {
                    ChainId(format!("{}-{}", old.id.0, k + 1))
                },
                place: ChainPlace {
                    anchor: anchor.clone(),
                    made_in,
                    snippet: snippet.clone(),
                },
                first: comment_of(top),
                replies,
                resolution: resolved.then(|| {
                    legacy
                        .resolutions
                        .get(&top.id)
                        .cloned()
                        .unwrap_or_else(|| legacy.fallback.clone())
                }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
