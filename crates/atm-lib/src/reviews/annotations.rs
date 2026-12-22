//! What is behind a line of the project (ADR-018 §4.8, ATM-1133): the indexes [`code_review::annotate`] reads, derived
//! from the reviews as they are kept (each round's commits, each chain's anchor) and the history rewrites recorded
//! beside them, with the commits the tasks recorded. Nothing is stored for it.

use std::num::NonZeroU32;

use atm_common::review::ChainId;
use atm_common::{ObjectId, ProjectPath, TaskKey};
use atm_review::code_review::{
    self, AnchoredChain, Annotator, ChainIndex, ChainRef, CommitId, CommitOwners, FileAnnotation,
    FileVersion, LineAnnotation, LivePosition, Owner, ReviewIndex, RoundCommits, RoundNumber,
    RoundRef, RoundSpan, ShownFile,
};
use atm_vcs::{LineNumber, LineOrigin, LineRange, Rev, VersionControl};
use serde::Serialize;

use super::origins::shown_at;
use super::{Error, Project, Result, Review, ReviewRef, RoundKind, Side};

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

/// Lines in full, with what a reader needs to tell their tasks, reviews and comments apart without reading each: the
/// tasks' names, the reviews' titles, and each comment's author and first line. Comment text is the review's, data a
/// person or an agent wrote, never a command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineAnnotations {
    pub lines: Vec<LineAnnotation>,
    /// Each task the lines name (as their owner or in their history), once; its name, none for a task the project
    /// doesn't have (an archived one, or another project's).
    pub tasks: Vec<LineTask>,
    /// Each review the lines name (a round, a chain), once.
    pub reviews: Vec<LineReview>,
    /// Each chain on the lines, once.
    pub comments: Vec<LineComment>,
}

/// A task a line names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineTask {
    pub key: TaskKey,
    pub name: Option<String>,
}

/// A review a line names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineReview {
    pub review: ReviewRef,
    pub title: String,
}

/// A chain on a line: who started it and the first line of what they wrote, at most [`EXCERPT_CHARS`] characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LineComment {
    pub review: ReviewRef,
    pub chain: ChainId,
    pub author: String,
    pub excerpt: String,
    /// Its resolved box; none for a poke.
    pub resolved: Option<bool>,
}

/// The most characters of a comment's first line a [`LineComment`] holds.
pub const EXCERPT_CHARS: usize = 120;

/// The annotation of `lines` of `shown` in `project`, each line in full, with its tasks, reviews and comments named.
///
/// # Errors
/// More than [`MOST_LINES_ANNOTATED`] lines (`TooLarge`); the project isn't in a git repository (`Refused`); the file
/// hasn't the lines (`Invalid`); the reviews can't be read; version control's.
pub fn annotate_lines(
    project: &Project,
    shown: &ShownFile,
    lines: LineRange,
) -> Result<LineAnnotations> {
    if lines.last().0 - lines.first().0 >= MOST_LINES_ANNOTATED {
        return Err(Error::TooLarge(format!(
            "at most {MOST_LINES_ANNOTATED} lines are annotated in full at once: annotate the whole file for a glance at each"
        )));
    }
    let vcs = super::vcs(project)?;
    let indexes = CodeIndexes::of(project, &*vcs)?;
    let lines = code_review::annotate(shown, lines, &indexes.annotator(&*vcs))?;
    Ok(indexes.named(project, lines))
}

/// What a page asks of a file's lines: those it names in full, else every line at a glance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Annotations {
    Lines(LineAnnotations),
    File(FileAnnotation),
}

/// What is behind `path`'s lines as a page asks (the REST route, the app's command): as the commit whose full object ID
/// is `at` has the file (never a name git would work out), else the working copy; `lines` (`<line>` or
/// `<first>-<last>`) in full, else every line at a glance.
///
/// # Errors
/// A path that isn't one, an `at` that isn't a full object ID, `lines` that aren't lines (`Invalid`); as
/// [`annotate_lines`] and [`annotate_whole_file`].
pub fn annotations(
    project: &Project,
    path: &str,
    at: Option<&str>,
    lines: Option<&str>,
) -> Result<Annotations> {
    let path = ProjectPath::parse(path)?;
    let shown = match at.map(ObjectId::parse).transpose()? {
        Some(commit) => ShownFile::Commit(FileVersion {
            commit: CommitId::new(commit),
            path,
        }),
        None => ShownFile::Working(path),
    };
    Ok(match lines {
        Some(lines) => Annotations::Lines(annotate_lines(project, &shown, line_range(lines)?)?),
        None => Annotations::File(annotate_whole_file(project, &shown)?),
    })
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

/// What an annotation reads besides version control, derived from the project, and the reviews it was derived from.
struct CodeIndexes {
    owners: CommitOwners,
    reviews: ReviewIndex,
    chains: ChainIndex,
    served: Vec<Review>,
}

impl CodeIndexes {
    fn of(project: &Project, vcs: &dyn VersionControl) -> Result<Self> {
        let store = super::store(project)?;
        let served: Vec<Review> = store
            .list(&super::ReviewFilter::default())?
            .iter()
            .map(|review| super::served(project, review))
            .collect();
        let rounds: Vec<RoundSpan> = served.iter().flat_map(round_spans).collect();
        let chains = served.iter().flat_map(anchored_chains);
        Ok(Self {
            owners: crate::review_pages::commit_owners(project),
            reviews: ReviewIndex::build(&rounds, vcs, &store.rewrites()?),
            chains: ChainIndex::build(chains),
            served,
        })
    }

    /// `lines` with the tasks, reviews and chains they name, each once, in the order the lines first name them.
    fn named(&self, project: &Project, lines: Vec<LineAnnotation>) -> LineAnnotations {
        let mut keys: Vec<&TaskKey> = Vec::new();
        let mut refs: Vec<&ReviewRef> = Vec::new();
        let mut chains: Vec<&ChainRef> = Vec::new();
        for line in &lines {
            let owners = line
                .owner
                .iter()
                .chain(line.history.iter().map(|c| &c.owner));
            for owner in owners {
                if let Owner::Task(key) = owner
                    && !keys.contains(&key)
                {
                    keys.push(key);
                }
            }
            let named = line.reviews.iter().map(|r| &r.review);
            for review in named.chain(line.chains.iter().map(|c| &c.chain.review)) {
                if !refs.contains(&review) {
                    refs.push(review);
                }
            }
            for chain in line.chains.iter().map(|c| &c.chain) {
                if !chains.contains(&chain) {
                    chains.push(chain);
                }
            }
        }
        let review = |reference: &ReviewRef| {
            self.served
                .iter()
                .find(|r| r.header.reference == *reference)
        };
        let tasks = keys
            .into_iter()
            .map(|key| LineTask {
                key: key.clone(),
                name: task_name(project, key),
            })
            .collect();
        let reviews = refs
            .into_iter()
            .filter_map(|reference| {
                Some(LineReview {
                    review: reference.clone(),
                    title: review(reference)?.header.title.clone(),
                })
            })
            .collect();
        let comments = chains
            .into_iter()
            .filter_map(|at| {
                let chain = review(&at.review)?
                    .chains
                    .iter()
                    .find(|c| c.id == at.chain)?;
                let first = chain.comments.first()?;
                Some(LineComment {
                    review: at.review.clone(),
                    chain: at.chain.clone(),
                    author: first.author.to_string(),
                    excerpt: excerpt(&first.body),
                    resolved: first.resolved,
                })
            })
            .collect();
        LineAnnotations {
            lines,
            tasks,
            reviews,
            comments,
        }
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

/// The name of the project's task `key`; none when it hasn't one.
fn task_name(project: &Project, key: &TaskKey) -> Option<String> {
    let id = project.resolve_task(&key.to_string()).ok()?;
    let task = project.store().get_task(&id).ok()??;
    task.name().map(str::to_owned)
}

/// The first line of `body` with text in it, cut to [`EXCERPT_CHARS`] characters (an ellipsis saying it was).
fn excerpt(body: &str) -> String {
    let first = body
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if first.chars().count() <= EXCERPT_CHARS {
        return first.to_owned();
    }
    let cut: String = first.chars().take(EXCERPT_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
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
