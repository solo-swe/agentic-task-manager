use std::sync::Arc;

use atm_common::{Error, Instant, ObjectId, ProjectPath, Result, TASK_DIR};
use atm_vcs::{ChangedFile, Diff, Rev, Vcs};

use crate::code_review::{
    ChainLines, CodeReview, CodeVersion, CommitCodeVersion, CommitId, DiffCodeVersion, Increment,
    LiveReview, Markdown, Round as CodeRound, RoundContent, RoundNumber, VersionTree, round_keep,
};
use crate::model::{Actor, FileChange, FileStatus, Patch, ReviewRef, Round, RoundKind};

/// A code review's rounds, each round's files made at most once while this lives (ATM-1134): a view and its chains'
/// places ask for the same rounds' trees over and over, and a stored change is applied again for each.
pub struct RoundTrees<'a> {
    review: &'a CodeReview,
    trees: std::sync::Mutex<std::collections::BTreeMap<u32, Rev>>,
    steps: std::sync::Mutex<std::collections::BTreeMap<(String, u32, u32), Arc<FileStep>>>,
    texts: std::sync::Mutex<std::collections::BTreeMap<FileInRound, Option<Arc<str>>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FileInRound {
    path: String,
    round: u32,
}

impl<'a> RoundTrees<'a> {
    /// `review`'s rounds, none of their trees made yet.
    #[must_use]
    pub fn new(review: &'a CodeReview) -> Self {
        Self {
            review,
            trees: std::sync::Mutex::default(),
            steps: std::sync::Mutex::default(),
            texts: std::sync::Mutex::default(),
        }
    }

    /// How file `path` changed from round `from` to round `to`, made at most once while this lives: every chain on the
    /// file is followed through the same steps.
    ///
    /// # Errors
    /// As [`Self::tree`]'s, and version control's when it can't compare the trees.
    pub fn step(&self, repo: &Vcs, path: &str, (from, to): (u32, u32)) -> Result<Arc<FileStep>> {
        let key = (path.to_owned(), from, to);
        if let Some(step) = self.kept_steps().get(&key) {
            return Ok(Arc::clone(step));
        }
        let (tree_a, tree_b) = (self.tree(repo, from)?, self.tree(repo, to)?);
        let diff = repo.diff_trees(&tree_a, &tree_b, &[path.to_owned()])?;
        let deleted = diff
            .lines()
            .take_while(|line| !line.starts_with("@@"))
            .any(|line| line.starts_with("deleted file mode"));
        let step = Arc::new(FileStep {
            hunks: hunks(&diff),
            file: if deleted {
                StepFile::Gone
            } else {
                StepFile::There
            },
        });
        self.kept_steps().insert(key, Arc::clone(&step));
        Ok(step)
    }

    /// File `path`'s text in round `number`, read at most once while this lives; none when the round hasn't it.
    ///
    /// # Errors
    /// As [`Self::tree`]'s.
    pub fn text(&self, repo: &Vcs, path: &str, number: u32) -> Result<Option<Arc<str>>> {
        let key = FileInRound {
            path: path.to_owned(),
            round: number,
        };
        if let Some(text) = self.kept_texts().get(&key) {
            return Ok(text.clone());
        }
        let text: Option<Arc<str>> = repo.file_in(&self.tree(repo, number)?, path).map(Arc::from);
        self.kept_texts().insert(key, text.clone());
        Ok(text)
    }

    fn kept_texts(
        &self,
    ) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<FileInRound, Option<Arc<str>>>> {
        self.texts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn kept_steps(
        &self,
    ) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<(String, u32, u32), Arc<FileStep>>>
    {
        self.steps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<u32, Rev>> {
        self.trees
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The review whose rounds they are.
    #[must_use]
    pub fn review(&self) -> &'a CodeReview {
        self.review
    }

    /// Round `number`.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't it.
    pub fn round(&self, number: u32) -> Result<&'a CodeRound> {
        let n = RoundNumber::new(number).ok_or_else(|| {
            Error::NotFound(format!(
                "{} has no round 0",
                self.review.identity().reference
            ))
        })?;
        self.review.round(n)
    }

    /// Round `number`'s files in `repo`, the review's repository ([`review_repository`]): its commit's, or its stored
    /// change applied where it was taken.
    ///
    /// # Errors
    /// No such round; version control's, when it can't make them (a base gone from this clone).
    pub fn tree(&self, repo: &Vcs, number: u32) -> Result<Rev> {
        if let Some(kept) = self.kept().get(&number) {
            return Ok(kept.clone());
        }
        let tree = match self.round(number)?.content.version.tree(&**repo)? {
            VersionTree::Commit(commit) => {
                let rev = commit.rev();
                let tree = repo.tree_of(&rev).map_err(|failure| {
                    if repo.resolve(&rev).is_some() {
                        return failure;
                    }
                    Error::NotFound(format!(
                        "{} round {number}: its commit {rev} isn't in this clone. Fetch it (git fetch), then open the review again",
                        self.review.identity().reference
                    ))
                })?;
                Rev::of(&tree)
            }
            VersionTree::Tree(tree) => Rev::of(&tree),
        };
        self.kept().insert(number, tree.clone());
        Ok(tree)
    }
}

/// A live review with its working copy now as its one round (ADR-018 §4.7, ATM-1123), never stored: what its page
/// shows, its chains placed in it. `working` is the working copy against the review's baseline ([`working_copy`]).
#[must_use]
pub fn with_working_copy(live: &LiveReview, working: Increment, at: Instant) -> CodeReview {
    let mut review = CodeReview::new(
        live.identity.clone(),
        live.data.clone(),
        Vec::new(),
        live.baseline.clone(),
    );
    review.submodule = working.submodule;
    let round = CodeRound {
        content: RoundContent {
            number: RoundNumber::FIRST,
            version: working.version,
            note: working.note,
            by: working.by,
        },
        at,
    };
    let _ = review.restore_round(round);
    review.chains_mut().extend(live.chains.iter().cloned());
    review
}

/// The files a diff changes, as a round lists them.
#[must_use]
pub fn file_changes(files: Vec<ChangedFile>) -> Vec<FileChange> {
    files
        .into_iter()
        .map(|f| FileChange {
            status: match (f.status, f.from) {
                ('A', _) => FileStatus::Added,
                ('D', _) => FileStatus::Deleted,
                ('R', Some(from)) => FileStatus::Renamed { from },
                _ => FileStatus::Modified,
            },
            path: f.path,
            binary: f.binary,
        })
        .collect()
}

fn increment(vcs: &Vcs, version: Box<dyn CodeVersion>, by: &Actor) -> Increment {
    Increment {
        version,
        submodule: vcs
            .shown_folder()
            .and_then(|folder| ProjectPath::parse(&folder).ok()),
        note: Markdown::new(""),
        by: by.clone(),
    }
}

fn stored(vcs: &Vcs, base: Option<&Rev>, patch: String, by: &Actor) -> Result<Increment> {
    let base = base
        .map(|b| ObjectId::parse(&b.to_string()).map(CommitId::new))
        .transpose()?;
    Ok(increment(
        vcs,
        Box::new(DiffCodeVersion {
            base,
            patch: Patch(patch),
        }),
        by,
    ))
}

/// The repository a round's commits are in (ATM-583): the project's (`vcs`), or the submodule's it records.
///
/// # Errors
/// `NotFound` when that submodule isn't checked out in this clone.
pub fn repository(vcs: &Vcs, round: &Round) -> Result<Vcs> {
    match &round.submodule {
        None => Ok(vcs.clone()),
        Some(folder) => vcs.submodule_at(folder).ok_or_else(|| {
            Error::NotFound(format!(
                "round {} is of the submodule {folder}, which isn't checked out here (git submodule update --init {folder})",
                round.number
            ))
        }),
    }
}

/// The repository `review`'s commits are in: the project's, or the submodule's it was opened in, checked out here.
///
/// # Errors
/// `NotFound` for a submodule that isn't checked out.
pub fn review_repository(vcs: &Vcs, review: &CodeReview) -> Result<Vcs> {
    match &review.submodule {
        None => Ok(vcs.clone()),
        Some(folder) => vcs.submodule_at(folder.as_str()).ok_or_else(|| {
            Error::NotFound(format!(
                "{} is of the submodule {folder}, which isn't checked out here (git submodule update --init {folder})",
                review.identity().reference
            ))
        }),
    }
}

/// The format a commit round is written in (ADR-018 §7: `rounds/N.json`'s `version`).
pub const COMMIT_ROUND_FORMAT: std::num::NonZeroU32 = std::num::NonZeroU32::MIN;

/// A round made of a commit range, and the commit the range starts at: a new review's baseline (ADR-018 §7), which a
/// later round doesn't start from ([`as_increment`] starts it where the round before ended).
#[derive(Debug, Clone, PartialEq)]
pub struct RangeRound {
    /// The commit round at the range's head.
    pub round: Increment,
    /// The commit the range starts at.
    pub base: ObjectId,
}

/// A round of a commit range (both resolved to their commits first, so the round names them for good): a commit
/// round at `head` (ADR-018 §2), and `base`, where a new review's work starts. Nothing of its diff is stored: its
/// files are read from git when it is shown ([`range_files`]).
///
/// # Errors
/// Either isn't a commit.
pub fn from_range(vcs: &Vcs, base: &str, head: &str, by: &Actor) -> Result<RangeRound> {
    let (base, head) = (commit(vcs, base)?, commit(vcs, head)?);
    Ok(RangeRound {
        round: commit_round(vcs, &head, by)?,
        base: ObjectId::parse(&base.to_string())?,
    })
}

/// The files a commit range changes, atm's task folder left out: what a review's dry run counts (ATM-1177).
///
/// # Errors
/// Either isn't a commit, or git fails.
pub fn range_files(vcs: &Vcs, base: &str, head: &str) -> Result<Vec<FileChange>> {
    let (base, head) = (commit(vcs, base)?, commit(vcs, head)?);
    Ok(file_changes(
        vcs.diff_range(&base, &head, &[TASK_DIR])?.files,
    ))
}

/// The files `round` changes, as a command's dry run counts them before anything is kept: a commit round's those of its
/// range from `base`, the commit it started at (none: no range to diff, so none), a stored change's those of its diff.
///
/// # Errors
/// Git can't diff the range.
pub fn files_changed(
    vcs: &Vcs,
    round: &Increment,
    base: Option<&ObjectId>,
) -> Result<Vec<FileChange>> {
    if let Some(change) = round.stored_change() {
        return Ok(crate::wire::files_of(&change.0));
    }
    match (base, round.version.commit()) {
        (Some(base), Some(head)) => range_files(vcs, base.as_str(), head.object().as_str()),
        _ => Ok(Vec::new()),
    }
}

/// A stored round of review `reference` kept (ADR-018 §7): a commit round's commit, in its repository, under the
/// round's keep, so a deleted branch or garbage collection never drops what the round shows. Any other round has no
/// commit of its own to keep.
///
/// # Errors
/// The round's submodule isn't here, a recorded commit that isn't a full object ID, a reference that can't name a
/// keep, or version control's (the round's keep holds another commit: a review folder copied from another clone).
pub fn keep(vcs: &Vcs, reference: &ReviewRef, round: &Round) -> Result<()> {
    let RoundKind::Commit { commit, .. } = &round.kind else {
        return Ok(());
    };
    let number = RoundNumber::new(round.number)
        .ok_or_else(|| Error::Invalid(format!("{reference} has a round 0")))?;
    repository(vcs, round)?.keep(&round_keep(reference, number)?, &recorded(commit)?)?;
    Ok(())
}

fn commit_round(vcs: &Vcs, commit: &Rev, by: &Actor) -> Result<Increment> {
    let commit = CommitId::new(ObjectId::parse(&commit.to_string())?);
    Ok(increment(vcs, Box::new(CommitCodeVersion { commit }), by))
}

fn commit(vcs: &Vcs, rev: &str) -> Result<Rev> {
    vcs.resolve(&Rev::new(rev)?)
        .map(|sha| Rev::of(&sha))
        .ok_or_else(|| Error::Invalid(format!("{rev} isn't a commit here")))
}

/// The commit a live review's working copy is compared with (ATM-1123): `rev`, as its commit's ID.
///
/// # Errors
/// `rev` isn't a commit here.
pub fn baseline(vcs: &Vcs, rev: &str) -> Result<ObjectId> {
    vcs.resolve(&Rev::new(rev)?)
        .ok_or_else(|| Error::Invalid(format!("{rev} isn't a commit here")))
}

fn recorded(id: &str) -> Result<Rev> {
    Rev::object_id(id)
}

/// A round of the working tree against `base` (`HEAD` by default): uncommitted changes, new files included, or a
/// live review's checkpoint.
///
/// # Errors
/// `base` isn't a commit, or git fails.
pub fn from_working(vcs: &Vcs, base: &str, by: &Actor) -> Result<Increment> {
    let base = commit(vcs, base)?;
    let diff = vcs.diff_working(&base, &[TASK_DIR])?;
    stored(vcs, Some(&base), diff.patch, by)
}

/// A live review's working copy against its `baseline` (ATM-1123), for [`with_working_copy`]: [`from_working`], a
/// binary file's change left out, as a stored change's is: a patch never carries its bytes.
///
/// # Errors
/// As [`from_working`]'s.
pub fn working_copy(vcs: &Vcs, baseline: &ObjectId, by: &Actor) -> Result<Increment> {
    let base = commit(vcs, baseline.as_str())?;
    let diff = vcs.diff_working(&base, &[TASK_DIR])?;
    let patch = crate::folder::convert::without_binaries(&diff.patch);
    stored(vcs, Some(&base), patch, by)
}

/// A round of files as they are, reviewed whole (a plan, a design).
///
/// # Errors
/// A file git can't read, or git fails.
pub fn from_files(vcs: &Vcs, paths: &[ProjectPath], by: &Actor) -> Result<Increment> {
    if paths.is_empty() {
        return Err(Error::Invalid("name at least one file to review".into()));
    }
    stored(vcs, None, vcs.diff_files(paths)?.patch, by)
}

/// Where a view of a review starts (ATM-725). A review is a chain of increments, one a round: round 1's from the
/// review's base to its result, round N's from round N−1's result to its own. A view adds up those between its start
/// and its round: the whole change of round N from the base, or what changed since round M.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundStart {
    /// The review's base: round 1's (its commit; nothing, for files reviewed whole). The whole change.
    Base,
    /// Round M's result: what rounds M+1 … N changed.
    Round(u32),
}

/// A view of a review: from `before` (a commit or a tree) to `after` (a tree), its diff and the files it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundView {
    /// Where it starts: the review's base commit, an earlier round's tree, or the empty tree.
    pub before: Rev,
    /// Where it ends: the round's tree.
    pub after: Rev,
    /// The diff and its files.
    pub diff: Diff,
}

/// The view of round `to` since `since` (ATM-725), the one way a view is made: round `to`'s tree against the
/// review's base or round M's tree, so it is the increments between them added up, however each round was opened (a
/// range from the review's base, from the round before, or from anywhere). Everything the two differ in, atm's task
/// folder left out; where a files round is in it, only the files those rounds name (ATM-622: a files round speaks
/// for the files it names, not for the others, which its tree doesn't have).
///
/// # Errors
/// No such round, a start not before `to`, the review's submodule not checked out here, or a round's tree can't be
/// had here (its base is gone from this clone).
pub fn between(vcs: &Vcs, trees: &RoundTrees, since: RoundStart, to: u32) -> Result<RoundView> {
    between_paths(vcs, trees, since, to, &[])
}

/// The same view, of `paths` alone when some are given (a page asking for the files it hasn't yet).
///
/// # Errors
/// As [`between`].
pub fn between_paths(
    vcs: &Vcs,
    trees: &RoundTrees,
    since: RoundStart,
    to: u32,
    paths: &[String],
) -> Result<RoundView> {
    let review = trees.review();
    let b = trees.round(to)?;
    if let RoundStart::Round(m) = since {
        if m >= to {
            return Err(Error::Invalid(format!(
                "round {to} since round {m}: name an earlier round"
            )));
        }
        trees.round(m)?;
    }
    let repo = review_repository(vcs, review)?;
    let after = trees.tree(&repo, to)?;
    let before = match since {
        RoundStart::Base => baseline_tree(&repo, review)?,
        RoundStart::Round(m) => trees.tree(&repo, m)?,
    };
    let start = match since {
        RoundStart::Base => 1,
        RoundStart::Round(m) => m,
    };
    let spanned: Vec<&CodeRound> = review
        .rounds()
        .iter()
        .filter(|r| (start..=to).contains(&r.content.number.get()))
        .collect();
    let only: Vec<String> = if spanned.iter().any(|r| files_reviewed_whole(r).is_some()) {
        let mut paths: Vec<String> = Vec::new();
        for round in &spanned {
            paths.extend(changed_files(&repo, trees, round)?);
        }
        if let Some(named) = files_reviewed_whole(b) {
            paths.retain(|p| named.contains(p));
        }
        paths.sort();
        paths.dedup();
        paths
    } else {
        Vec::new()
    };
    let only = if paths.is_empty() {
        only
    } else {
        let asked: Vec<String> = paths
            .iter()
            .filter(|p| only.is_empty() || only.contains(p))
            .cloned()
            .collect();
        if asked.is_empty() {
            return Ok(RoundView {
                before,
                after,
                diff: atm_vcs::Diff::default(),
            });
        }
        asked
    };
    let diff = repo.diff_between(&before, &after, &only, &[TASK_DIR])?;
    Ok(RoundView {
        before,
        after,
        diff,
    })
}

fn files_reviewed_whole(round: &CodeRound) -> Option<Vec<String>> {
    let diff = round
        .content
        .version
        .as_any()
        .downcast_ref::<DiffCodeVersion>()?;
    diff.base.is_none().then(|| round_files(round))
}

fn changed_files(repo: &Vcs, trees: &RoundTrees, round: &CodeRound) -> Result<Vec<String>> {
    if round.stored_change().is_some() {
        return Ok(round_files(round));
    }
    let number = round.content.number.get();
    let start = match number {
        1 => baseline_tree(repo, trees.review())?,
        _ => trees.tree(repo, number - 1)?,
    };
    let diff = repo.diff_between(&start, &trees.tree(repo, number)?, &[], &[TASK_DIR])?;
    Ok(diff.files.into_iter().map(|f| f.path).collect())
}

fn baseline_tree(repo: &Vcs, review: &CodeReview) -> Result<Rev> {
    match review.baseline().history_point() {
        Some(_) => Ok(review.baseline().tree(&**repo)?.rev()),
        None => Ok(Rev::of(&repo.empty_tree()?)),
    }
}

fn round_files(round: &CodeRound) -> Vec<String> {
    round
        .stored_change()
        .map(|patch| {
            crate::wire::files_of(&patch.0)
                .into_iter()
                .map(|f| f.path)
                .collect()
        })
        .unwrap_or_default()
}

/// Whether a comment made on round `made_on` is in the view of round `to` since `since` (ATM-725): the view holds
/// that round's increment. A comment on a round after it, or (since round M) on round M or before, is on another round.
#[must_use]
pub fn in_view(since: RoundStart, to: u32, made_on: u32) -> bool {
    made_on <= to
        && match since {
            RoundStart::Base => true,
            RoundStart::Round(m) => made_on > m,
        }
}

/// What a new round of a commit range says of its start (ATM-725, ADR-018 §2): a commit round after a round that
/// ended at a commit starts where that round ended, whatever base its range named (`base`: one from the review's
/// baseline, or from anywhere else), so each round's own change is what it changed: the words saying so when the
/// range named another base. Every commit of the range is in it: another task's commit made meanwhile shows as that
/// task's lines (ADR-018 §4.3), never left out. Nothing for anything else: a working or files round, a range after one
/// of those (no commit to start from), a round of another repository, a range whose previous round's commit isn't in
/// this clone (made in another, or gone), or a range that started where the round before ended.
#[must_use]
pub fn range_moved(
    vcs: &Vcs,
    review: &CodeReview,
    new: &Increment,
    base: Option<&ObjectId>,
) -> Option<String> {
    let previous = review.rounds().last()?;
    let (last, _head, base) = (
        previous.content.version.commit()?,
        new.version.commit()?,
        base?,
    );
    if review.submodule != new.submodule {
        return None;
    }
    let last = last.to_string();
    let repo = review_repository(vcs, review).ok()?;
    commit(&repo, &last).ok()?;
    let short = |sha: &str| sha.chars().take(12).collect::<String>();
    (base.as_str() != last).then(|| {
        format!(
            "its range started at {}, not where round {} ended ({}): recorded from there, so the round is what it changed",
            short(base.as_str()),
            previous.content.number,
            short(&last)
        )
    })
}

/// What changed from round `from` to round `to` of a review (§3.6's "between two rounds"): [`between`] since round
/// `from`.
///
/// # Errors
/// As [`between`]'s.
pub fn compare(vcs: &Vcs, trees: &RoundTrees, from: u32, to: u32) -> Result<Patch> {
    Ok(Patch(
        between(vcs, trees, RoundStart::Round(from), to)?.diff.patch,
    ))
}

/// A part of a file a diff changed: `old_len` lines from `old_start` became `new_len` from `new_start` (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// Where the old lines start.
    pub old_start: u32,
    /// How many old lines.
    pub old_len: u32,
    /// Where the new lines start.
    pub new_start: u32,
    /// How many new lines.
    pub new_len: u32,
    /// Its lines in order, each as git marks it: `' '` kept, `-` removed, `+` added.
    pub ops: String,
}

/// The hunks of a patch (`@@ -a,b +c,d @@`, a missing length being 1), with their lines' marks.
#[must_use]
pub fn hunks(patch: &str) -> Vec<Hunk> {
    let range = |text: &str| -> Option<(u32, u32)> {
        let (start, len) = text.split_once(',').unwrap_or((text, "1"));
        Some((start.parse().ok()?, len.parse().ok()?))
    };
    let mut out: Vec<Hunk> = Vec::new();
    for line in patch.lines() {
        if let Some(header) = line.strip_prefix("@@ -") {
            let mut parts = header.split(' ');
            let parsed = (|| {
                let (old_start, old_len) = range(parts.next()?)?;
                let (new_start, new_len) = range(parts.next()?.strip_prefix('+')?)?;
                Some(Hunk {
                    old_start,
                    old_len,
                    new_start,
                    new_len,
                    ops: String::new(),
                })
            })();
            out.extend(parsed);
        } else if line.starts_with("diff --git") {
            out.push(Hunk {
                old_start: 0,
                old_len: 0,
                new_start: 0,
                new_len: 0,
                ops: String::from("x"),
            });
        } else if let (Some(hunk), Some(op @ (' ' | '-' | '+'))) =
            (out.last_mut(), line.chars().next())
            && !hunk.ops.ends_with('x')
        {
            hunk.ops.push(op);
        }
    }
    out.retain(|h| h.ops != "x");
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineMapping {
    Kept(u32),
    Replaced(u32),
    Removed(u32),
}

impl LineMapping {
    fn line(self) -> u32 {
        match self {
            Self::Kept(line) | Self::Replaced(line) | Self::Removed(line) => line,
        }
    }
}

fn count(run: usize) -> u32 {
    u32::try_from(run).unwrap_or(u32::MAX)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnchorEnd {
    Start,
    End,
}

fn map_in_hunk(hunk: &Hunk, line: u32, end: AnchorEnd) -> LineMapping {
    let ops: Vec<char> = hunk.ops.chars().collect();
    let (mut old, mut new) = (hunk.old_start, hunk.new_start);
    let mut at = 0;
    while at < ops.len() {
        match ops[at] {
            ' ' if old == line => return LineMapping::Kept(new),
            ' ' => (old, new, at) = (old + 1, new + 1, at + 1),
            '-' => {
                let removed = ops[at..].iter().take_while(|op| **op == '-').count();
                let added = ops[at + removed..]
                    .iter()
                    .take_while(|op| **op == '+')
                    .count();
                if (old..old.saturating_add(count(removed))).contains(&line) {
                    let last_removed = line - old + 1 == count(removed);
                    let place = if end == AnchorEnd::End && last_removed {
                        count(added).saturating_sub(1)
                    } else {
                        (line - old).min(count(added).saturating_sub(1))
                    };
                    return if added == 0 {
                        LineMapping::Removed(new)
                    } else {
                        LineMapping::Replaced(new + place)
                    };
                }
                old = old.saturating_add(count(removed));
                new = new.saturating_add(count(added));
                at += removed + added;
            }
            _ => (new, at) = (new + 1, at + 1),
        }
    }
    LineMapping::Removed(new)
}

fn map_line(hunks: &[Hunk], line: u32) -> LineMapping {
    map_edge(hunks, line, AnchorEnd::Start)
}

fn map_edge(hunks: &[Hunk], line: u32, end: AnchorEnd) -> LineMapping {
    let mut delta: i64 = 0;
    for hunk in hunks {
        let inside =
            hunk.old_len > 0 && hunk.old_start <= line && line < hunk.old_start + hunk.old_len;
        if inside {
            return map_in_hunk(hunk, line, end);
        }
        let before = if hunk.old_len == 0 {
            hunk.old_start < line
        } else {
            hunk.old_start + hunk.old_len <= line
        };
        if before {
            delta += i64::from(hunk.new_len) - i64::from(hunk.old_len);
        }
    }
    LineMapping::Kept(u32::try_from(i64::from(line) + delta).unwrap_or(1).max(1))
}

/// Where a chain shows in a later round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// About the review, or a whole file: wherever it is.
    Whole,
    /// At these lines.
    At((u32, u32)),
    /// Its text is gone: shown at the place it was, linking to the round and lines it was made on; nowhere when its
    /// file is gone.
    Drifted {
        last: Option<(u32, u32)>,
        made_on: u32,
        lines: (u32, u32),
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuoteMatch {
    WholeLines,
    LineContaining,
}

fn find_quote(quote: &str, text: &str, near: u32, matching: QuoteMatch) -> Option<(u32, u32)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let all: Vec<&str> = quote.lines().map(str::trim).collect();
    let first = all.iter().position(|l| !l.is_empty()).unwrap_or(all.len());
    let last = all
        .iter()
        .rposition(|l| !l.is_empty())
        .map_or(first, |l| l + 1);
    let wanted: Vec<&str> = all[first..last.max(first)].to_vec();
    if wanted.is_empty() {
        return None;
    }
    let count = u32::try_from(wanted.len()).ok()?;
    let mut found: Vec<u32> = lines
        .windows(wanted.len())
        .enumerate()
        .filter(|(_, window)| *window == wanted.as_slice())
        .filter_map(|(i, _)| u32::try_from(i + 1).ok())
        .collect();
    if found.is_empty() && wanted.len() == 1 && matching == QuoteMatch::LineContaining {
        found = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.contains(wanted[0]))
            .filter_map(|(i, _)| u32::try_from(i + 1).ok())
            .collect();
    }
    let start = found.into_iter().min_by_key(|start| start.abs_diff(near))?;
    Some((start, start + count - 1))
}

/// One round's change to a file, as an anchor is followed through it: the diff's hunks, and whether the file is still
/// there after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStep {
    pub hunks: Vec<Hunk>,
    pub file: StepFile,
}

/// Whether a file is still there after a round's change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepFile {
    There,
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum StepPlace {
    Kept((u32, u32)),
    PartlyKept { span: (u32, u32), kept: Vec<u32> },
    Rewritten((u32, u32)),
    Removed,
}

fn track(lines: (u32, u32), hunks: &[Hunk]) -> StepPlace {
    let surviving = |end: AnchorEnd| -> Vec<LineMapping> {
        (lines.0..=lines.1)
            .map(|line| map_edge(hunks, line, end))
            .filter(|mapped| !matches!(mapped, LineMapping::Removed(_)))
            .collect()
    };
    let (starts, ends) = (surviving(AnchorEnd::Start), surviving(AnchorEnd::End));
    let (Some(start), Some(end)) = (
        starts.iter().map(|m| m.line()).min(),
        ends.iter().map(|m| m.line()).max(),
    ) else {
        return StepPlace::Removed;
    };
    let span = (start, end.max(start));
    let kept: Vec<u32> = starts
        .iter()
        .filter_map(|m| match m {
            LineMapping::Kept(line) => Some(*line),
            _ => None,
        })
        .collect();
    let every_line = usize::try_from(lines.1 - lines.0 + 1).unwrap_or(usize::MAX);
    match kept.len() {
        0 => StepPlace::Rewritten(span),
        n if n == every_line => StepPlace::Kept(span),
        _ => StepPlace::PartlyKept { span, kept },
    }
}

fn any_with_text(lines: &[u32], text: &str) -> bool {
    let all: Vec<&str> = text.lines().collect();
    lines.iter().any(|line| {
        usize::try_from(*line)
            .ok()
            .and_then(|n| all.get(n.checked_sub(1)?))
            .is_some_and(|l| !l.trim().is_empty())
    })
}

fn lines_of(text: &str, (first, last): (u32, u32)) -> Option<String> {
    let skip = usize::try_from(first.min(last).checked_sub(1)?).ok()?;
    let take = usize::try_from(first.abs_diff(last) + 1).ok()?;
    let picked: Vec<&str> = text.lines().skip(skip).take(take).collect();
    (!picked.is_empty()).then(|| picked.join("\n"))
}

fn point(line: u32, text: &str) -> (u32, u32) {
    let line = line.min(count(text.lines().count())).max(1);
    (line, line)
}

/// What a comment's lines said: their own text in the round it was made on, and the quote stored with it (text selected
/// in a rendered document is the text as drawn, which never equals the source's lines).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AnchorText<'a> {
    pub lines: Option<&'a str>,
    pub quote: Option<&'a str>,
}

/// Where `lines` of a file, made on round `made_on`, are after each of `steps` in turn, as a CRDT keeps a position: lines
/// added above move them, lines added among them widen them. When none of them is left as it was, their text is looked
/// for first, as text that moved was removed in one place and added in another: their own lines whole when others took
/// their place, else a line containing the quote. Not found, they drift: to the lines that took their place, or to the
/// place their text was, which moves on with the later steps. `text_after` gives the file's text after a step, by its
/// place among them, asked for only when the text is looked for or a place is kept inside the file.
#[must_use]
pub fn follow<'s>(
    lines: (u32, u32),
    anchor: AnchorText,
    steps: impl IntoIterator<Item = &'s FileStep>,
    text_after: impl Fn(usize) -> Option<Arc<str>>,
    made_on: u32,
) -> Placement {
    let mut at = (lines.0.min(lines.1), lines.0.max(lines.1));
    let mut gone = false;
    let mut changed = false;
    for (index, step) in steps.into_iter().enumerate() {
        if step.file == StepFile::Gone {
            return Placement::Drifted {
                last: None,
                made_on,
                lines,
            };
        }
        let text = || text_after(index).unwrap_or_else(|| Arc::from(""));
        let was = map_line(&step.hunks, at.0).line();
        if gone {
            at = point(was, &text());
            continue;
        }
        let found = |matching| {
            let wanted = match matching {
                QuoteMatch::WholeLines => anchor.lines.or(anchor.quote),
                QuoteMatch::LineContaining => anchor.quote.or(anchor.lines),
            };
            wanted.and_then(|q| find_quote(q, &text(), was, matching))
        };
        let place = match track(at, &step.hunks) {
            StepPlace::PartlyKept { span, kept } if !any_with_text(&kept, &text()) => {
                StepPlace::Rewritten(span)
            }
            StepPlace::PartlyKept { span, .. } => StepPlace::Kept(span),
            other => other,
        };
        match place {
            StepPlace::Kept(next) | StepPlace::PartlyKept { span: next, .. } => at = next,
            StepPlace::Rewritten(next) => {
                if let Some(moved) = found(QuoteMatch::WholeLines) {
                    at = moved;
                } else {
                    (at, changed) = (next, true);
                }
            }
            StepPlace::Removed => {
                if let Some(moved) = found(QuoteMatch::LineContaining) {
                    at = moved;
                } else {
                    (at, gone) = (point(was, &text()), true);
                }
            }
        }
    }
    if gone || changed {
        Placement::Drifted {
            last: Some(at),
            made_on,
            lines,
        }
    } else {
        Placement::At(at)
    }
}

/// Where a chain on `lines` of round `made_on` (none for a whole file's or the review's) shows in round `to`.
///
/// # Errors
/// No such round, or a round's tree can't be had here.
pub fn place(
    vcs: &Vcs,
    trees: &RoundTrees,
    lines: Option<ChainLines>,
    made_on: u32,
    to: u32,
) -> Result<Placement> {
    let Some(at) = lines else {
        return Ok(Placement::Whole);
    };
    if made_on == to {
        return Ok(Placement::At(at.lines));
    }
    trees.round(made_on)?;
    trees.round(to)?;
    let repo = review_repository(vcs, trees.review())?;
    let path = at.path.to_string();
    let rounds: Vec<u32> = if made_on < to {
        (made_on..=to).collect()
    } else {
        vec![made_on, to]
    };
    let steps = rounds
        .windows(2)
        .map(|pair| trees.step(&repo, &path, (pair[0], pair[1])))
        .collect::<Result<Vec<_>>>()?;
    let text_after = |index: usize| trees.text(&repo, &path, rounds[index + 1]).ok().flatten();
    let own_lines = trees
        .text(&repo, &path, made_on)?
        .and_then(|text| lines_of(&text, at.lines));
    let anchor = AnchorText {
        lines: own_lines.as_deref(),
        quote: at.quote.as_deref(),
    };
    Ok(follow(
        at.lines,
        anchor,
        steps.iter().map(|step| &**step),
        text_after,
        made_on,
    ))
}

mod commit_files;
pub use commit_files::with_commit_files;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
