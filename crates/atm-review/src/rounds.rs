//! Rounds from git, compared, and anchors followed (docs/code-review-design.md §3.3, §3.6, ATM-564).
//!
//! A round is made from a commit range, the working tree against a commit (uncommitted changes, a live review's
//! checkpoints), or files as they are; its diff is kept (binary files only listed). atm's own task folder is never in
//! it: the task file a task's commit carries, and the reviews themselves, aren't the change under review. Two rounds compare by their
//! trees: a range's head, or the round's files rebuilt from its base and its diff (no snapshots). A chain's anchor
//! moves to a later round through the change between the two: the lines around it move it; inside a changed part its
//! quote finds it again; else it has **drifted**, shown at its last place, with the round and lines it was made on.

use atm_common::{Error, Instant, ObjectId, ProjectPath, Result, TASK_DIR};
use atm_vcs::{ChangedFile, Diff, Rev, Vcs};

use crate::code_review::{
    ChainPlace, CodeReview, CodeVersion, CommitCodeVersion, CommitId, DiffCodeVersion, Increment,
    LiveReview, Markdown, Round as CodeRound, RoundContent, RoundNumber, VersionTree, round_keep,
};
use crate::model::{Actor, FileChange, FileStatus, Patch, ReviewRef, Round, RoundKind};

/// A code review's rounds, each round's files made at most once while this lives (ATM-1134): a view and its chains'
/// places ask for the same rounds' trees over and over, and a stored change is applied again for each.
pub struct RoundTrees<'a> {
    review: &'a CodeReview,
    trees: std::cell::RefCell<std::collections::BTreeMap<u32, Rev>>,
}

impl<'a> RoundTrees<'a> {
    /// `review`'s rounds, none of their trees made yet.
    #[must_use]
    pub fn new(review: &'a CodeReview) -> Self {
        Self {
            review,
            trees: std::cell::RefCell::default(),
        }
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
        if let Some(kept) = self.trees.borrow().get(&number) {
            return Ok(kept.clone());
        }
        // A commit's by its tree, as a stored change's is: the object a view's sides are read from
        let tree = match self.round(number)?.content.version.tree(&**repo)? {
            VersionTree::Commit(commit) => Rev::of(&repo.tree_of(&commit.rev())?),
            VersionTree::Tree(tree) => Rev::of(&tree),
        };
        self.trees.borrow_mut().insert(number, tree.clone());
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
    // Round 1 of a review with none: it is the next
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

/// A round of `version` made with `vcs`: the project's repository, or a submodule's ([`Vcs::submodule_at`]), which it
/// records.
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

/// A round of the change `patch` stored, on `base` (none: on no files).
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

/// A commit round at `commit` (a full SHA), storing none of its diff.
fn commit_round(vcs: &Vcs, commit: &Rev, by: &Actor) -> Result<Increment> {
    let commit = CommitId::new(ObjectId::parse(&commit.to_string())?);
    Ok(increment(vcs, Box::new(CommitCodeVersion { commit }), by))
}

/// A revision someone named, as its commit's full SHA: what a round records.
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

/// A round's commit, as `rounds/N.json` has it: a full object ID (ATM-659; a round's files are read with
/// [`RoundKind::check`] first, and atm writes only SHAs there).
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
    // The rounds the view spans: from the first (the base) or from round M, to round N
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
        // Round N a files round: only its files (one of an earlier round it doesn't name isn't deleted)
        if let Some(named) = files_reviewed_whole(b) {
            paths.retain(|p| named.contains(p));
        }
        paths.sort();
        paths.dedup();
        paths
    } else {
        Vec::new()
    };
    let diff = repo.diff_between(&before, &after, &only, &[TASK_DIR])?;
    Ok(RoundView {
        before,
        after,
        diff,
    })
}

/// The files a round of files reviewed whole names, from before rounds were commits (a plan, a design: a stored change
/// on no files); none for any other round.
fn files_reviewed_whole(round: &CodeRound) -> Option<Vec<String>> {
    let diff = round
        .content
        .version
        .as_any()
        .downcast_ref::<DiffCodeVersion>()?;
    diff.base.is_none().then(|| round_files(round))
}

/// The files a round changes, atm's task folder left out: its stored change's, or a commit round's, from where it
/// starts to its commit.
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

/// Where `review`'s work starts, in `repo`: its baseline commit, or the empty tree for files reviewed whole.
fn baseline_tree(repo: &Vcs, review: &CodeReview) -> Result<Rev> {
    match review.baseline().history_point() {
        Some(_) => Ok(review.baseline().tree(&**repo)?.rev()),
        None => Ok(Rev::of(&repo.empty_tree()?)),
    }
}

/// The files a round's stored change changes; none for a round at a commit.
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
            // The next file's: no more lines for the hunk before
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

/// Where an old line is in the new text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineMapping {
    /// Kept, at this line.
    Kept(u32),
    /// Removed; the new text goes on at this line.
    Removed(u32),
}

impl LineMapping {
    fn line(self) -> u32 {
        match self {
            Self::Kept(line) | Self::Removed(line) => line,
        }
    }
}

/// Where old line `line` went: through the hunk it is in, line by line, or moved by the hunks before it.
fn map_line(hunks: &[Hunk], line: u32) -> LineMapping {
    let mut delta: i64 = 0;
    for hunk in hunks {
        let inside =
            hunk.old_len > 0 && hunk.old_start <= line && line < hunk.old_start + hunk.old_len;
        if inside {
            let (mut old, mut new) = (hunk.old_start, hunk.new_start);
            for op in hunk.ops.chars() {
                match op {
                    ' ' if old == line => return LineMapping::Kept(new),
                    '-' if old == line => return LineMapping::Removed(new),
                    ' ' => (old, new) = (old + 1, new + 1),
                    '-' => old += 1,
                    _ => new += 1,
                }
            }
            return LineMapping::Removed(new);
        }
        // A hunk of n old lines covers old_start..old_start + n - 1; one of none inserts after old_start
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
    /// Its quote is gone: shown at its last place, linking to the round and lines it was made on.
    Drifted {
        /// Its last known place in the later round.
        last: (u32, u32),
        /// The round it was made on.
        made_on: u32,
        /// The lines it was made on.
        lines: (u32, u32),
    },
}

/// The lines `quote` is on in `text`, nearest to `near`: consecutive lines equal to its own (spaces at the ends
/// ignored), or a line holding it (a selection in the rendered view).
fn find_quote(quote: &str, text: &str, near: u32) -> Option<(u32, u32)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let wanted: Vec<&str> = quote
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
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
    if found.is_empty() && wanted.len() == 1 {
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

/// Where `lines` (with their `quote`) of a file go when `hunks` change it into `new_text`: carried over when every
/// line is kept and nothing is inserted between them; else found again by the quote; else drifted.
#[must_use]
pub fn follow(
    lines: (u32, u32),
    quote: Option<&str>,
    hunks: &[Hunk],
    new_text: Option<&str>,
    made_on: u32,
) -> Placement {
    // A reversed range is never written (ATM-670): read as its two ends in order, never an empty list to index
    let (first, last) = (lines.0.min(lines.1), lines.0.max(lines.1));
    let mapped: Vec<LineMapping> = (first..=last).map(|line| map_line(hunks, line)).collect();
    let (start, end) = (map_line(hunks, first).line(), map_line(hunks, last).line());
    let moved = (start, end.max(start));
    let Some(new_text) = new_text else {
        return Placement::Drifted {
            last: moved,
            made_on,
            lines,
        };
    };
    let kept = mapped.iter().all(|m| matches!(m, LineMapping::Kept(_)));
    if kept && end - start == last - first {
        return Placement::At(moved);
    }
    match quote.and_then(|q| find_quote(q, new_text, moved.0)) {
        Some(found) => Placement::At(found),
        None => Placement::Drifted {
            last: moved,
            made_on,
            lines,
        },
    }
}

/// Where a chain at `place`, made on round `made_on`, shows in round `to`.
///
/// # Errors
/// No such round, or a round's tree can't be had here.
pub fn place(
    vcs: &Vcs,
    trees: &RoundTrees,
    place: &ChainPlace,
    made_on: u32,
    to: u32,
) -> Result<Placement> {
    let Some(at) = place.lines() else {
        return Ok(Placement::Whole);
    };
    if made_on == to {
        return Ok(Placement::At(at.lines));
    }
    trees.round(made_on)?;
    trees.round(to)?;
    let repo = review_repository(vcs, trees.review())?;
    let tree_a = trees.tree(&repo, made_on)?;
    let tree_b = trees.tree(&repo, to)?;
    let path = at.path.to_string();
    let between = repo.diff_trees(&tree_a, &tree_b, std::slice::from_ref(&path))?;
    let new_text = repo.file_in(&tree_b, &path);
    Ok(follow(
        at.lines,
        at.quote.as_deref(),
        &hunks(&between),
        new_text.as_deref(),
        made_on,
    ))
}

mod commit_files;
pub use commit_files::with_commit_files;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
