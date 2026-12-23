//! What is behind a line (ADR-018 §4.8): for lines of a file at a commit or in the working copy, the task that wrote
//! each, every commit that changed it and whose it was, the review rounds those commits went through, and the comments
//! on it, those on an earlier version of it marked. Nothing new is stored: each answer is a lookup on version
//! control's blame and line history, the [`CommitOwners`], the reviews' rounds and the chains' anchors, the last two
//! through the indexes here, derived from the reviews.
//!
//! A layer with no I/O (§11.1): it reads version control only through the [`VersionControl`] it is given.

use std::collections::{HashMap, HashSet};

use atm_common::review::{ChainId, ReviewRef};
use atm_common::{Error, ProjectPath, Result};
use atm_vcs::{LineNumber, LineOrigin, LineRange, LineStep, VersionControl};
use serde::Serialize;

use super::{
    Anchor, CommitId, CommitOwners, FileVersion, Owner, Placement, Rewrite, RoundNumber, place,
};

/// A round of a review: what a line's reviews are listed as.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, specta::Type)]
pub struct RoundRef {
    pub review: ReviewRef,
    pub round: RoundNumber,
}

/// A round and the commits it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundSpan {
    pub round: RoundRef,
    pub commits: RoundCommits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundCommits {
    /// Those after `start` (the round before's commit, or the review's baseline), up to and with `end`, its own commit.
    Range { start: CommitId, end: CommitId },
    /// These alone: a round of the review's own commits of a range that held other work's too.
    Listed(Vec<CommitId>),
}

/// Which review rounds hold a commit: each round's range, walked once. A commit a recorded rewrite made into another is
/// indexed under both, so a line whose commit was rebased still finds the review that saw it before (C10).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewIndex {
    rounds_of: HashMap<CommitId, Vec<RoundRef>>,
}

impl ReviewIndex {
    /// The index of `rounds`, each commit under its own ID and what each of `rewrites`, in the order they were
    /// recorded, made of it. A round whose range version control can't list (its commits gone from the repository: a
    /// history rewritten with no record of it, or a clone that never had them, CR-490 c1) holds none of the commits
    /// the lines can have, and is left out: one old review never hides every other's.
    #[must_use]
    pub fn build(rounds: &[RoundSpan], vcs: &dyn VersionControl, rewrites: &[Rewrite]) -> Self {
        let mut rounds_of = HashMap::<CommitId, Vec<RoundRef>>::new();
        for span in rounds {
            let commits = match &span.commits {
                RoundCommits::Range { start, end } => {
                    let Ok(listed) = vcs.commits_between(&start.rev(), &end.rev()) else {
                        continue;
                    };
                    listed
                        .into_iter()
                        .map(|(commit, _)| CommitId::new(commit))
                        .collect()
                }
                RoundCommits::Listed(commits) => commits.clone(),
            };
            for commit in commits {
                for id in rewritten(commit, rewrites) {
                    let listed = rounds_of.entry(id).or_default();
                    if !listed.contains(&span.round) {
                        listed.push(span.round.clone());
                    }
                }
            }
        }
        Self { rounds_of }
    }

    /// The rounds that hold `commit`, in the order they were given.
    #[must_use]
    pub fn rounds_of(&self, commit: &CommitId) -> &[RoundRef] {
        self.rounds_of.get(commit).map_or(&[], Vec::as_slice)
    }
}

/// `commit`, then what each rewrite made of it or of a commit an earlier one made of it.
fn rewritten(commit: CommitId, rewrites: &[Rewrite]) -> Vec<CommitId> {
    let mut ids = vec![commit];
    for rewrite in rewrites {
        for pair in &rewrite.pairs {
            if let Some(new) = &pair.new
                && ids.contains(&pair.old)
                && !ids.contains(new)
            {
                ids.push(new.clone());
            }
        }
    }
    ids
}

/// A chain, in a code review or a live review.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, specta::Type)]
pub struct ChainRef {
    pub review: ReviewRef,
    pub chain: ChainId,
}

/// A chain and where it points: what [`ChainIndex`] is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchoredChain {
    pub chain: ChainRef,
    pub anchor: Anchor,
}

/// Which chains point at a line or a file. A chain on lines is found by its anchor, the first line's blame origin, the
/// same for the line in every later commit; a rewrite moved the anchors already (§4.6), so nothing here follows one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChainIndex {
    on_origin: HashMap<LineOrigin, Vec<ChainRef>>,
    /// The chains on lines, by the path their origin has, to find those on an earlier version of a line
    on_path: HashMap<ProjectPath, Vec<(LineOrigin, ChainRef)>>,
    on_file: HashMap<ProjectPath, Vec<ChainRef>>,
    /// The chains on lines not committed yet, by their path and their line in the working copy
    live: HashMap<(ProjectPath, LineNumber), Vec<ChainRef>>,
}

impl ChainIndex {
    /// The index of `chains`; one on the whole review points at no line or file, and isn't in it.
    pub fn build(chains: impl IntoIterator<Item = AnchoredChain>) -> Self {
        let mut index = Self::default();
        for AnchoredChain { chain, anchor } in chains {
            match anchor {
                Anchor::Line(origin) => {
                    index
                        .on_path
                        .entry(origin.path.clone())
                        .or_default()
                        .push((origin.clone(), chain.clone()));
                    index.on_origin.entry(origin).or_default().push(chain);
                }
                Anchor::Live(at) => index
                    .live
                    .entry((at.path, at.line))
                    .or_default()
                    .push(chain),
                Anchor::File(file) => index.on_file.entry(file.path).or_default().push(chain),
                Anchor::Review => {}
            }
        }
        index
    }

    fn on_origin(&self, origin: &LineOrigin) -> &[ChainRef] {
        self.on_origin.get(origin).map_or(&[], Vec::as_slice)
    }

    fn live(&self, path: &ProjectPath, line: LineNumber) -> &[ChainRef] {
        self.live
            .get(&(path.clone(), line))
            .map_or(&[], Vec::as_slice)
    }
}

/// What [`annotate`] reads: the project's version control, its commit → task record and the derived indexes.
#[derive(Debug, Clone, Copy)]
pub struct Annotator<'a> {
    pub vcs: &'a dyn VersionControl,
    pub owners: &'a CommitOwners,
    pub reviews: &'a ReviewIndex,
    pub chains: &'a ChainIndex,
}

/// The file annotated: as one commit has it, or as the working copy has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShownFile {
    Commit(FileVersion),
    Working(ProjectPath),
}

impl ShownFile {
    fn path(&self) -> &ProjectPath {
        match self {
            Self::Commit(file) => &file.path,
            Self::Working(path) => path,
        }
    }
}

/// Everything behind one line, as the review page's annotations and `atm code annotate` show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LineAnnotation {
    pub line: LineNumber,
    /// Its blame origin; none for a line of the working copy not committed yet.
    pub origin: Option<LineOrigin>,
    /// The task that wrote it as it is now (its origin's); none while it isn't committed.
    pub owner: Option<Owner>,
    /// Every commit that changed it, newest first, back to the one that added it.
    pub history: Vec<LineChange>,
    /// The review rounds those commits went through, each once, by the newest commit's first.
    pub reviews: Vec<RoundRef>,
    /// The comments on it: on it as it is, or on an earlier version of it.
    pub chains: Vec<LineChain>,
}

/// One commit that changed a line, and whose it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LineChange {
    pub commit: CommitId,
    pub owner: Owner,
}

/// A chain on a line, and whether it was made on the line as it is or on an earlier version of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LineChain {
    pub chain: ChainRef,
    pub version: LineVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum LineVersion {
    /// Anchored to the line's origin, or, not committed, to the line in the working copy: made on it as it is now.
    Current,
    /// Anchored to an earlier version, which `changed_by`, a commit of the line's history, changed since (the
    /// review page's outdated comments).
    Earlier { changed_by: CommitId },
}

/// The annotation of `lines` of `shown`, each line in full: its history is one walk of version control's line log, so
/// a range costs one per line.
///
/// # Errors
/// `Invalid` when the file hasn't the lines; version control's, when it can't blame the file, follow a line back or
/// place a chain.
pub fn annotate(
    shown: &ShownFile,
    lines: LineRange,
    ctx: &Annotator,
) -> Result<Vec<LineAnnotation>> {
    let origins = origins(shown, ctx.vcs)?;
    let (first, last) = (lines.first().0 as usize, lines.last().0 as usize);
    if last > origins.len() {
        return Err(Error::Invalid(format!(
            "lines {first} to {last} aren't in {}: it has {} lines",
            shown.path(),
            origins.len()
        )));
    }
    let mut earlier = EarlierChains::new(shown, ctx)?;
    let mut annotations = Vec::with_capacity(last - first + 1);
    for (index, origin) in origins.iter().enumerate().take(last).skip(first - 1) {
        let line = LineNumber(u32::try_from(index + 1).unwrap_or(u32::MAX));
        annotations.push(match origin {
            Some(origin) => committed_line(line, origin, &mut earlier, ctx)?,
            None => LineAnnotation {
                line,
                origin: None,
                owner: None,
                history: Vec::new(),
                reviews: Vec::new(),
                chains: current(ctx.chains.live(shown.path(), line)),
            },
        });
    }
    Ok(annotations)
}

fn committed_line(
    line: LineNumber,
    origin: &LineOrigin,
    earlier: &mut EarlierChains,
    ctx: &Annotator,
) -> Result<LineAnnotation> {
    let at = CommitId::new(origin.commit.clone());
    let only = LineRange::new(origin.line, origin.line)
        .ok_or_else(|| Error::failed(format!("version control's blame gave {origin:?} line 0")))?;
    let steps = ctx.vcs.line_history(None, &at.rev(), &origin.path, only)?;
    let mut chains = current(ctx.chains.on_origin(origin));
    chains.extend(earlier.on(&steps)?);
    let history: Vec<CommitId> = steps
        .into_iter()
        .map(|step| CommitId::new(step.commit))
        .collect();
    let mut reviews = Vec::new();
    for commit in &history {
        for round in ctx.reviews.rounds_of(commit) {
            if !reviews.contains(round) {
                reviews.push(round.clone());
            }
        }
    }
    Ok(LineAnnotation {
        line,
        origin: Some(origin.clone()),
        owner: Some(ctx.owners.owner(&at, ctx.vcs)),
        history: history
            .into_iter()
            .map(|commit| LineChange {
                owner: ctx.owners.owner(&commit, ctx.vcs),
                commit,
            })
            .collect(),
        reviews,
        chains,
    })
}

fn current(chains: &[ChainRef]) -> Vec<LineChain> {
    chains
        .iter()
        .map(|chain| LineChain {
            chain: chain.clone(),
            version: LineVersion::Current,
        })
        .collect()
}

/// The chains on earlier versions of the shown file's lines, among the chains on lines of a path the file has or its
/// lines came from. An earlier version of a line was written by a commit of its history, older than its origin, and a
/// chain on it is anchored there; the next newer commit of the history changed it, and the lines that commit changed,
/// as its parent had them, are the line's version then. So a chain anchored to an older commit of the history that,
/// placed in the parent of the commit after it, is on one of the lines that commit changed, was made on an earlier
/// version of the line (as `git log -L` follows a line: a change of several lines is one change of each).
struct EarlierChains<'a> {
    candidates: Vec<(&'a LineOrigin, &'a ChainRef)>,
    vcs: &'a dyn VersionControl,
}

impl<'a> EarlierChains<'a> {
    fn new(shown: &ShownFile, ctx: &Annotator<'a>) -> Result<Self> {
        let mut paths = HashSet::from([shown.path().clone()]);
        paths.extend(
            origins(shown, ctx.vcs)?
                .into_iter()
                .flatten()
                .map(|origin| origin.path),
        );
        let candidates = paths
            .iter()
            .filter_map(|path| ctx.chains.on_path.get(path))
            .flatten()
            .map(|(origin, chain)| (origin, chain))
            .collect();
        Ok(Self {
            candidates,
            vcs: ctx.vcs,
        })
    }

    /// The chains on an earlier version of the line whose history is `steps`.
    fn on(&mut self, steps: &[LineStep]) -> Result<Vec<LineChain>> {
        let mut found = Vec::new();
        for &(anchor, chain) in &self.candidates {
            // The newer step after the one that wrote the anchored version: the commit that changed it
            let Some((newer, before)) = steps.windows(2).find_map(|pair| match &pair[0].before {
                Some(before) if pair[1].commit == anchor.commit => Some((&pair[0], before)),
                _ => None,
            }) else {
                continue;
            };
            if let Placement::On { path, line } =
                place(anchor, &CommitId::new(before.commit.clone()), self.vcs)?
                && path == before.path
                && before.lines.first() <= line
                && line <= before.lines.last()
            {
                found.push(LineChain {
                    chain: chain.clone(),
                    version: LineVersion::Earlier {
                        changed_by: CommitId::new(newer.commit.clone()),
                    },
                });
            }
        }
        Ok(found)
    }
}

/// Each line's blame origin: none for a line of the working copy not committed yet.
fn origins(shown: &ShownFile, vcs: &dyn VersionControl) -> Result<Vec<Option<LineOrigin>>> {
    match shown {
        ShownFile::Commit(file) => Ok(vcs
            .line_origins(&file.commit.rev(), &file.path)?
            .into_iter()
            .map(Some)
            .collect()),
        ShownFile::Working(path) => vcs.working_line_origins(path),
    }
}

/// A whole file at a glance, as the review page's annotations mark its lines: each line's task, the rounds that saw it
/// as it is and the chains on it as it is, from one blame; and the chains on the whole file. A line's history and the
/// chains on its earlier versions are [`annotate`]'s, asked when a line is opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct FileAnnotation {
    pub lines: Vec<LineSummary>,
    pub file_chains: Vec<ChainRef>,
}

/// One line of a [`FileAnnotation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LineSummary {
    pub line: LineNumber,
    /// Its blame origin; none for a line of the working copy not committed yet.
    pub origin: Option<LineOrigin>,
    /// The task that wrote it as it is now; none while it isn't committed.
    pub owner: Option<Owner>,
    /// The rounds that hold its origin's commit: those that saw it as it is.
    pub reviews: Vec<RoundRef>,
    /// The chains on it as it is.
    pub chains: Vec<ChainRef>,
}

/// The annotation of the whole of `shown`: one blame.
///
/// # Errors
/// Version control's, when it can't blame the file.
pub fn annotate_file(shown: &ShownFile, ctx: &Annotator) -> Result<FileAnnotation> {
    let lines = origins(shown, ctx.vcs)?
        .into_iter()
        .enumerate()
        .map(|(index, origin)| {
            let line = LineNumber(u32::try_from(index + 1).unwrap_or(u32::MAX));
            match origin {
                Some(origin) => {
                    let at = CommitId::new(origin.commit.clone());
                    LineSummary {
                        line,
                        owner: Some(ctx.owners.owner(&at, ctx.vcs)),
                        reviews: ctx.reviews.rounds_of(&at).to_vec(),
                        chains: ctx.chains.on_origin(&origin).to_vec(),
                        origin: Some(origin),
                    }
                }
                None => LineSummary {
                    line,
                    origin: None,
                    owner: None,
                    reviews: Vec::new(),
                    chains: ctx.chains.live(shown.path(), line).to_vec(),
                },
            }
        })
        .collect();
    Ok(FileAnnotation {
        lines,
        file_chains: ctx
            .chains
            .on_file
            .get(shown.path())
            .cloned()
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests;
