//! What is behind a line of the project (ADR-018 §4.8, ATM-1133): the indexes [`code_review::annotate`] reads, derived
//! from the reviews as they are kept (each round's commits, each chain's anchor) and the history rewrites recorded
//! beside them, with the commits the tasks recorded. Nothing is stored for it.

use std::num::NonZeroU32;

use atm_common::{ObjectId, ProjectPath};
use atm_review::code_review::{
    self, AnchoredChain, Annotator, ChainIndex, ChainRef, CommitId, CommitOwners, FileAnnotation,
    FileVersion, LineAnnotation, LivePosition, ReviewIndex, RoundCommits, RoundNumber, RoundRef,
    RoundSpan, ShownFile,
};
use atm_vcs::{LineNumber, LineOrigin, LineRange, Rev, VersionControl};

use super::origins::shown_at;
use super::{Error, Project, Result, Review, RoundKind, Side};

/// The most lines annotated in full at once: each is a walk of its history (`git log -L`), so a file's lines at a
/// glance are [`annotate_whole_file`]'s, one blame.
pub const MOST_LINES_ANNOTATED: u32 = 200;

/// The lines `text` names, `<line>` or `<first>-<last>`, each from 1.
///
/// # Errors
/// `Invalid`: anything else, or a range that runs backwards.
pub fn line_range(text: &str) -> Result<LineRange> {
    let number = |part: &str| part.parse::<u32>().ok().map(LineNumber);
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    number(first)
        .zip(number(last))
        .and_then(|(first, last)| LineRange::new(first, last))
        .ok_or_else(|| {
            Error::Invalid(format!(
                "{text:?} isn't a line or a range of lines (`<line>` or `<first>-<last>`, from 1)"
            ))
        })
}

/// The file a command names: `path` (from `cwd`), as revision `at` has it (any name git resolves to a commit: `HEAD~2`,
/// a branch, a short ID), else as the working copy has it.
///
/// # Errors
/// The project isn't in a git repository (`Refused`); a path outside the repository, or a revision that isn't one or
/// names no commit (`Invalid`).
pub fn shown_file(
    project: &Project,
    path: &str,
    at: Option<&str>,
    cwd: &std::path::Path,
) -> Result<ShownFile> {
    let vcs = super::vcs(project)?;
    let path = vcs
        .paths(&[path.to_owned()], Some(cwd))?
        .into_iter()
        .next()
        .ok_or_else(|| Error::Invalid(format!("{path:?}: not a file of the project")))?;
    let Some(at) = at else {
        return Ok(ShownFile::Working(path));
    };
    let commit = vcs
        .resolve(&Rev::new(at)?)
        .ok_or_else(|| Error::Invalid(format!("{at:?}: no commit git knows by that name")))?;
    Ok(ShownFile::Commit(FileVersion {
        commit: CommitId::new(commit),
        path,
    }))
}

/// The annotation of `lines` of `shown` in `project`, each line in full.
///
/// # Errors
/// More than [`MOST_LINES_ANNOTATED`] lines (`TooLarge`); the project isn't in a git repository (`Refused`); the file
/// hasn't the lines (`Invalid`); the reviews can't be read; version control's.
pub fn annotate_lines(
    project: &Project,
    shown: &ShownFile,
    lines: LineRange,
) -> Result<Vec<LineAnnotation>> {
    if lines.last().0 - lines.first().0 >= MOST_LINES_ANNOTATED {
        return Err(Error::TooLarge(format!(
            "at most {MOST_LINES_ANNOTATED} lines are annotated in full at once: annotate the whole file for a glance at each"
        )));
    }
    let vcs = super::vcs(project)?;
    let indexes = CodeIndexes::of(project, &*vcs)?;
    code_review::annotate(shown, lines, &indexes.annotator(&*vcs))
}

/// The annotation of the whole of `shown` in `project`, at a glance.
///
/// # Errors
/// The project isn't in a git repository (`Refused`); the reviews can't be read; version control's.
pub fn annotate_whole_file(project: &Project, shown: &ShownFile) -> Result<FileAnnotation> {
    let vcs = super::vcs(project)?;
    let indexes = CodeIndexes::of(project, &*vcs)?;
    code_review::annotate_file(shown, &indexes.annotator(&*vcs))
}

/// What an annotation reads besides version control, derived from the project.
struct CodeIndexes {
    owners: CommitOwners,
    reviews: ReviewIndex,
    chains: ChainIndex,
}

impl CodeIndexes {
    fn of(project: &Project, vcs: &dyn VersionControl) -> Result<Self> {
        let store = super::store(project)?;
        let reviews = store.reviews()?;
        let rounds: Vec<RoundSpan> = reviews.iter().flat_map(round_spans).collect();
        let chains = reviews.iter().flat_map(anchored_chains);
        Ok(Self {
            owners: crate::review_pages::commit_owners(project),
            reviews: ReviewIndex::build(&rounds, vcs, &store.rewrites()?)?,
            chains: ChainIndex::build(chains),
        })
    }

    fn annotator<'a>(&'a self, vcs: &'a dyn VersionControl) -> Annotator<'a> {
        Annotator {
            vcs,
            owners: &self.owners,
            reviews: &self.reviews,
            chains: &self.chains,
        }
    }
}

/// The commits each of `review`'s rounds holds, in its own repository: a round of a submodule's commits, of the working
/// copy or of files reviewed whole holds none of the project's.
fn round_spans(review: &Review) -> Vec<RoundSpan> {
    let commit = |text: &str| ObjectId::parse(text).ok().map(CommitId::new);
    review
        .rounds
        .iter()
        .filter(|round| round.submodule.is_none())
        .filter_map(|round| {
            let commits = match &round.kind {
                RoundKind::Commits { commits, .. } => {
                    RoundCommits::Listed(commits.iter().filter_map(|c| commit(c)).collect())
                }
                kind => RoundCommits::Range {
                    start: CommitId::new(shown_at(review, round, Side::Old)?),
                    end: commit(kind.end_commit()?)?,
                },
            };
            Some(RoundSpan {
                round: RoundRef {
                    review: review.header.reference.clone(),
                    round: RoundNumber::new(round.number)?,
                },
                commits,
            })
        })
        .collect()
}

/// `review`'s chains, each where it points: its first line's blame origin; a live review's line not committed yet, by
/// its line in the working copy and its text; a whole file, at the commit it was made on (the review's baseline for a
/// live review's); the whole review. A chain on lines with no origin (one made before 0.52.0, or on the old side of a
/// working round) points at no line any commit has, and isn't listed.
fn anchored_chains(review: &Review) -> Vec<AnchoredChain> {
    review
        .chains
        .iter()
        .filter_map(|chain| {
            let anchor = &chain.anchor;
            let at = match (&anchor.origin, &anchor.path, anchor.lines) {
                (Some(origin), _, _) => code_review::Anchor::Line(LineOrigin {
                    commit: origin.commit.clone(),
                    path: origin.path.clone(),
                    line: LineNumber(origin.line.get()),
                }),
                (None, None, _) => code_review::Anchor::Review,
                (None, Some(path), None) => {
                    let commit = match anchor.round {
                        Some(made_on) => review
                            .rounds
                            .iter()
                            .find(|r| r.number == made_on)
                            .and_then(|round| shown_at(review, round, anchor.side)),
                        None => review.header.baseline.clone(),
                    }?;
                    code_review::Anchor::File(FileVersion {
                        commit: CommitId::new(commit),
                        path: ProjectPath::parse(path).ok()?,
                    })
                }
                (None, Some(path), Some((first, _))) => {
                    let live = anchor.round.is_none() && anchor.side == Side::New;
                    code_review::Anchor::Live(LivePosition {
                        path: ProjectPath::parse(path).ok().filter(|_| live)?,
                        line: LineNumber(NonZeroU32::new(first)?.get()),
                        content: anchor
                            .quote
                            .as_deref()
                            .and_then(|quote| quote.lines().next())
                            .unwrap_or_default()
                            .to_owned(),
                    })
                }
            };
            Some(AnchoredChain {
                chain: ChainRef {
                    review: review.header.reference.clone(),
                    chain: chain.id.clone(),
                },
                anchor: at,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
