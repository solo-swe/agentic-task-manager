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

use crate::code_review::{CodeReview, ReviewModel, RoundNumber, round_keep};
use crate::model::{
    Actor, Anchor, FileChange, FileStatus, Patch, Review, ReviewRef, Round, RoundKind,
};
use crate::store::NewRound;

/// What comparing a review's rounds reads: a round's diff. Its rounds as the review holds them, or those and one not
/// stored: a live review's working copy now, shown before it is a checkpoint (ATM-576).
pub trait RoundDiffs {
    /// Round `round`'s diff.
    ///
    /// # Errors
    /// No such round, or one that stored no change (a round at a commit).
    fn diff_of(&self, round: u32) -> Result<Patch>;

    /// Round `round`'s tree, when [`round_tree`] rebuilt it before and it was kept (ATM-1134); none otherwise.
    fn kept_tree(&self, _round: u32) -> Option<Rev> {
        None
    }

    /// Keeps round `round`'s tree, once [`round_tree`] rebuilt it, so it isn't rebuilt again while it is kept.
    fn keep_tree(&self, _round: u32, _tree: &Rev) {}
}

impl RoundDiffs for ReviewModel {
    fn diff_of(&self, round: u32) -> Result<Patch> {
        self.rounds()
            .iter()
            .find(|r| r.content.number.get() == round)
            .and_then(crate::code_review::Round::stored_change)
            .cloned()
            .ok_or_else(|| {
                Error::NotFound(format!(
                    "{} has no stored change for round {round}",
                    self.identity().reference
                ))
            })
    }
}

/// A review's rounds read through `S`, each round's tree rebuilt at most once while this lives (ATM-1134): a view and
/// its chains' places ask for the same rounds' trees over and over, and a round of own commits is rebuilt from every
/// round before it.
pub struct RoundTrees<'a, S: RoundDiffs + ?Sized> {
    rounds: &'a S,
    trees: std::cell::RefCell<std::collections::BTreeMap<u32, Rev>>,
}

impl<'a, S: RoundDiffs + ?Sized> RoundTrees<'a, S> {
    /// `rounds`, none of their trees kept yet.
    #[must_use]
    pub fn new(rounds: &'a S) -> Self {
        Self {
            rounds,
            trees: std::cell::RefCell::default(),
        }
    }
}

impl<S: RoundDiffs + ?Sized> RoundDiffs for RoundTrees<'_, S> {
    fn diff_of(&self, round: u32) -> Result<Patch> {
        self.rounds.diff_of(round)
    }

    fn kept_tree(&self, round: u32) -> Option<Rev> {
        let kept = self.trees.borrow().get(&round).cloned();
        kept.or_else(|| self.rounds.kept_tree(round))
    }

    fn keep_tree(&self, round: u32, tree: &Rev) {
        self.trees.borrow_mut().insert(round, tree.clone());
        self.rounds.keep_tree(round, tree);
    }
}

/// A review's working copy now as round `number`, after its stored rounds: what a live review shows until a comment
/// makes it a checkpoint (ATM-576).
#[must_use]
pub fn unstored(number: u32, new: NewRound, at: Instant) -> (Round, Patch) {
    (
        Round {
            number,
            kind: new.kind,
            submodule: new.submodule,
            files: new.files,
            by: new.by,
            at,
            note: new.note,
        },
        new.patch,
    )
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

/// A round made with `vcs`: the project's repository, or a submodule's ([`Vcs::submodule_at`]), which it records.
fn round(vcs: &Vcs, kind: RoundKind, diff: Diff, by: &Actor) -> NewRound {
    NewRound {
        kind,
        submodule: vcs.shown_folder(),
        files: file_changes(diff.files),
        patch: Patch(diff.patch),
        by: by.clone(),
        note: None,
    }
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

/// The one repository two rounds are compared in; `Invalid` when they are of different ones (the project's and a
/// submodule's): their trees are in different repositories.
fn shared_repository(vcs: &Vcs, a: &Round, b: &Round) -> Result<Vcs> {
    if a.submodule != b.submodule {
        let name = |r: &Round| {
            r.submodule.as_ref().map_or_else(
                || "the project".to_string(),
                |f| format!("the submodule {f}"),
            )
        };
        return Err(Error::Invalid(format!(
            "round {} is of {} and round {} of {}: rounds of different repositories don't compare",
            a.number,
            name(a),
            b.number,
            name(b)
        )));
    }
    repository(vcs, b)
}

/// The format a commit round is written in (ADR-018 §7: `rounds/N.json`'s `version`).
pub const COMMIT_ROUND_FORMAT: std::num::NonZeroU32 = std::num::NonZeroU32::MIN;

/// A round made of a commit range, and the commit the range starts at: a new review's baseline (ADR-018 §7), which a
/// later round doesn't start from ([`as_increment`] starts it where the round before ended).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeRound {
    /// The commit round at the range's head.
    pub round: NewRound,
    /// The commit the range starts at.
    pub base: ObjectId,
}

/// A round of a commit range (both resolved to their commits first, so the round names them for good): a commit
/// round at `head` (ADR-018 §2), and `base`, where a new review's work starts. Nothing of its diff is stored, only the
/// files it changes, so a list of rounds is read without a diff.
///
/// # Errors
/// Either isn't a commit, or git fails.
pub fn from_range(vcs: &Vcs, base: &str, head: &str, by: &Actor) -> Result<RangeRound> {
    let (base, head) = (commit(vcs, base)?, commit(vcs, head)?);
    let diff = vcs.diff_range(&base, &head, &[TASK_DIR])?;
    Ok(RangeRound {
        round: commit_round(vcs, head.to_string(), diff, by),
        base: ObjectId::parse(&base.to_string())?,
    })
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

/// A commit round at `commit`, listing the files `diff` changes and storing none of it.
fn commit_round(vcs: &Vcs, commit: String, diff: Diff, by: &Actor) -> NewRound {
    let kind = RoundKind::Commit {
        commit,
        version: COMMIT_ROUND_FORMAT,
    };
    NewRound {
        patch: Patch::default(),
        ..round(vcs, kind, diff, by)
    }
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
pub fn from_working(vcs: &Vcs, base: &str, by: &Actor) -> Result<NewRound> {
    let base = commit(vcs, base)?;
    let diff = vcs.diff_working(&base, &[TASK_DIR])?;
    let base = base.to_string();
    Ok(round(vcs, RoundKind::Working { base }, diff, by))
}

/// A round of files as they are, reviewed whole (a plan, a design).
///
/// # Errors
/// A file git can't read, or git fails.
pub fn from_files(vcs: &Vcs, paths: &[ProjectPath], by: &Actor) -> Result<NewRound> {
    if paths.is_empty() {
        return Err(Error::Invalid("name at least one file to review".into()));
    }
    Ok(round(vcs, RoundKind::Files, vcs.diff_files(paths)?, by))
}

/// A round's tree: a range's head commit's, else its files rebuilt from its base (the empty tree for files reviewed
/// whole) and its diff, binary files left as they were.
///
/// # Errors
/// The base is gone from this clone, or the diff doesn't apply to it; the round's submodule isn't checked out here.
pub fn tree(vcs: &Vcs, round: &Round, patch: &Patch) -> Result<Rev> {
    let vcs = &repository(vcs, round)?;
    let binary: Vec<String> = round
        .files
        .iter()
        .filter(|f| f.binary)
        .map(|f| f.path.clone())
        .collect();
    let tree = match &round.kind {
        RoundKind::Range { head, .. } | RoundKind::Commit { commit: head, .. } => {
            vcs.tree_of(&recorded(head)?)
        }
        RoundKind::Working { base } => vcs.tree_after(Some(&recorded(base)?), &patch.0, &binary),
        RoundKind::Files => vcs.tree_after(None, &patch.0, &binary),
        RoundKind::Commits { .. } => {
            return Err(Error::Invalid(format!(
                "round {} is rebuilt from the round before: read it with round_tree",
                round.number
            )));
        }
    }?;
    Ok(Rev::of(&tree))
}

/// Round `number`'s tree, as [`tree`] has it, and for a round of the review's own commits (ATM-786) the round
/// before's tree with its diff applied: it is rebuilt from the rounds before it, as far back as they go. One `store`
/// kept ([`RoundDiffs::kept_tree`]) is taken as it is, and one rebuilt is kept.
///
/// # Errors
/// No such round, or no round before a round of own commits; a tree can't be had here, as [`tree`]'s.
pub fn round_tree<S: RoundDiffs + ?Sized>(
    vcs: &Vcs,
    store: &S,
    review: &Review,
    number: u32,
) -> Result<Rev> {
    if let Some(kept) = store.kept_tree(number) {
        return Ok(kept);
    }
    let tree = rebuilt_tree(vcs, store, review, number)?;
    store.keep_tree(number, &tree);
    Ok(tree)
}

/// Round `number`'s tree, made as [`round_tree`] says.
fn rebuilt_tree<S: RoundDiffs + ?Sized>(
    vcs: &Vcs,
    store: &S,
    review: &Review,
    number: u32,
) -> Result<Rev> {
    let round = round_of(review, number)?;
    let commits = match &round.kind {
        RoundKind::Commits { commits, .. } => commits,
        // A commit's tree: its diff isn't read (a commit round has none stored)
        RoundKind::Range { .. } | RoundKind::Commit { .. } => {
            return tree(vcs, round, &Patch::default());
        }
        RoundKind::Working { .. } | RoundKind::Files => {
            return tree(vcs, round, &store.diff_of(number)?);
        }
    };
    let patch = store.diff_of(number)?;
    let before = review
        .rounds
        .iter()
        .filter(|r| r.number < number)
        .max_by_key(|r| r.number)
        .ok_or_else(|| {
            Error::Invalid(format!(
                "round {number} is rebuilt from the round before, and there is none"
            ))
        })?;
    let from = round_tree(vcs, store, review, before.number)?;
    let repo = repository(vcs, round)?;
    // Each commit's binary files, read from the commits rather than the round's list: a round recorded before
    // ATM-1027 doesn't list them
    let changed = commits
        .iter()
        .map(|sha| Ok((recorded(sha)?, binaries_changed(&repo, sha)?)))
        .collect::<Result<Vec<_>>>()?;
    let mut skip = binary_of(round);
    skip.extend(
        changed
            .iter()
            .flat_map(|(_, binary)| binary.iter().cloned()),
    );
    let mut tree = Rev::of(&repo.tree_after(Some(&from), &patch.0, &skip)?);
    for (commit, binary) in &changed {
        tree = with_binaries(&repo, &tree, commit, binary)?;
    }
    Ok(tree)
}

/// The binary files commit `sha` changes (atm's task folder left out), as it changed its first parent.
fn binaries_changed(repo: &Vcs, sha: &str) -> Result<Vec<String>> {
    let commit = Rev::new(sha)?;
    let parent = Rev::new(&format!("{sha}^"))?;
    Ok(repo
        .diff_range(&parent, &commit, &[TASK_DIR])?
        .files
        .into_iter()
        .filter(|f| f.binary)
        .map(|f| f.path)
        .collect())
}

/// `tree` with `binary` as `commit` has them (ATM-1027): a patch doesn't carry binary files, so a round rebuilt from
/// patches takes them from the commit that changed them. `tree` itself when there are none.
fn with_binaries(repo: &Vcs, tree: &Rev, commit: &Rev, binary: &[String]) -> Result<Rev> {
    if binary.is_empty() {
        return Ok(tree.clone());
    }
    Ok(Rev::of(&repo.tree_with(tree, commit, binary)?))
}

/// The binary files a round lists, which its patch doesn't carry.
fn binary_of(round: &Round) -> Vec<String> {
    round
        .files
        .iter()
        .filter(|f| f.binary)
        .map(|f| f.path.clone())
        .collect()
}

fn round_of(review: &Review, number: u32) -> Result<&Round> {
    review
        .rounds
        .iter()
        .find(|r| r.number == number)
        .ok_or_else(|| {
            Error::NotFound(format!("{} has no round {number}", review.header.reference))
        })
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
/// No such round, a start not before `to`, rounds of different repositories, or a round's tree can't be had here (its
/// base is gone from this clone).
pub fn between<S: RoundDiffs + ?Sized>(
    vcs: &Vcs,
    store: &S,
    review: &Review,
    since: RoundStart,
    to: u32,
) -> Result<RoundView> {
    let b = round_of(review, to)?;
    let first = review
        .rounds
        .iter()
        .min_by_key(|r| r.number)
        .ok_or_else(|| Error::NotFound(format!("{} has no rounds", review.header.reference)))?;
    let from = match since {
        RoundStart::Base => first,
        RoundStart::Round(m) if m >= to => {
            return Err(Error::Invalid(format!(
                "round {to} since round {m}: name an earlier round"
            )));
        }
        RoundStart::Round(m) => round_of(review, m)?,
    };
    let repo = shared_repository(vcs, from, b)?;
    let after = round_tree(vcs, store, review, to)?;
    let before = match (since, &first.kind) {
        (
            RoundStart::Base,
            RoundKind::Range { base, .. }
            | RoundKind::Commits { base, .. }
            | RoundKind::Working { base },
        ) => recorded(base)?,
        (RoundStart::Base, RoundKind::Commit { .. }) => match &review.header.baseline {
            Some(base) => recorded(base.as_str())?,
            None => {
                return Err(Error::Invalid(format!(
                    "{} records no baseline: where its work starts isn't known",
                    review.header.reference
                )));
            }
        },
        (RoundStart::Base, RoundKind::Files) => Rev::of(&repo.empty_tree()?),
        (RoundStart::Round(m), _) => round_tree(vcs, store, review, m)?,
    };
    // The rounds the view spans: from the first (the base) or from round M, to round N
    let start = match since {
        RoundStart::Base => first.number,
        RoundStart::Round(m) => m,
    };
    let spanned: Vec<&Round> = review
        .rounds
        .iter()
        .filter(|r| (start..=to).contains(&r.number))
        .collect();
    let only: Vec<String> = if spanned.iter().any(|r| r.kind == RoundKind::Files) {
        let mut paths: Vec<String> = spanned
            .iter()
            .flat_map(|r| r.files.iter().map(|f| f.path.clone()))
            .collect();
        // Round N a files round: only its files (one of an earlier round it doesn't name isn't deleted)
        if b.kind == RoundKind::Files {
            paths.retain(|p| b.files.iter().any(|f| &f.path == p));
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

/// A new round as its increment (ATM-725, ADR-018 §2): a commit round after a round that ended at a commit starts
/// where that round ended, whatever base its range named (`base`: one from the review's baseline, or from anywhere
/// else), so each round's own change is what it changed; with the words saying so when the range named another base.
/// Its files are listed from there. Every commit of the range is in it: another task's commit made meanwhile shows as
/// that task's lines (ADR-018 §4.3), never left out. Anything else as it is: a working or files round, a range after
/// one of those (no commit to start from), and a range whose previous round isn't in this clone.
#[must_use]
pub fn as_increment(
    vcs: &Vcs,
    review: &Review,
    new: NewRound,
    base: Option<&ObjectId>,
) -> (NewRound, Option<String>) {
    let Some(previous) = review.rounds.iter().max_by_key(|r| r.number) else {
        return (new, None);
    };
    let (Some(last), RoundKind::Commit { commit: head, .. }, Some(base)) =
        (previous.kind.end_commit(), &new.kind, base)
    else {
        return (new, None);
    };
    let base = base.as_str();
    if previous.submodule != new.submodule {
        return (new, None);
    }
    let short = |sha: &str| sha.chars().take(12).collect::<String>();
    let moved = (base != last).then(|| {
        format!(
            "its range started at {}, not where round {} ended ({}): recorded from there, so the round is what it changed",
            short(base),
            previous.number,
            short(last)
        )
    });
    // The round before's head not in this clone (made in another, or gone): kept as given, the views still add up
    // from the rounds' trees wherever they can be had
    let Ok(repo) = repository(vcs, previous) else {
        return (new, None);
    };
    let Ok(diff) = commit(&repo, last)
        .and_then(|from| Ok((from, commit(&repo, head)?)))
        .and_then(|(from, to)| repo.diff_range(&from, &to, &[TASK_DIR]))
    else {
        return (new, None);
    };
    (commit_round(&repo, head.clone(), diff, &new.by), moved)
}

/// What changed from round `from` to round `to` of a review (§3.6's "between two rounds"): [`between`] since round
/// `from`.
///
/// # Errors
/// As [`between`]'s.
pub fn compare<S: RoundDiffs + ?Sized>(
    vcs: &Vcs,
    store: &S,
    review: &Review,
    from: u32,
    to: u32,
) -> Result<Patch> {
    Ok(Patch(
        between(vcs, store, review, RoundStart::Round(from), to)?
            .diff
            .patch,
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

/// Where a chain made on an earlier round shows in round `to`.
///
/// # Errors
/// No such round, or a round's tree can't be had here.
pub fn place<S: RoundDiffs + ?Sized>(
    vcs: &Vcs,
    store: &S,
    review: &Review,
    anchor: &Anchor,
    to: u32,
) -> Result<Placement> {
    let (Some(path), Some(lines)) = (&anchor.path, anchor.lines) else {
        return Ok(Placement::Whole);
    };
    // A live review's chain was made on no round: it is placed in the working copy (ATM-1123), never followed here
    let Some(made_on) = anchor.round else {
        return Err(Error::Invalid(
            "a live review's comment was made on no round to follow it from".into(),
        ));
    };
    if made_on == to {
        return Ok(Placement::At(lines));
    }
    let (a, b) = (round_of(review, made_on)?, round_of(review, to)?);
    let repo = shared_repository(vcs, a, b)?;
    let tree_a = round_tree(vcs, store, review, a.number)?;
    let tree_b = round_tree(vcs, store, review, b.number)?;
    let vcs = &repo;
    let between = vcs.diff_trees(&tree_a, &tree_b, std::slice::from_ref(path))?;
    let new_text = vcs.file_in(&tree_b, path);
    Ok(follow(
        lines,
        anchor.quote.as_deref(),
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
