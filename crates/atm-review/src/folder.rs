//! The file store (docs/code-review-design.md §3.3, §3.10): a project's reviews in `.agentic-task-manager/reviews/`,
//! one folder per review, committed with the code.
//!
//! ```text
//! reviews/
//!   CR-7-3fa1/         the number, and the end of its UUID (random: two clones' CR-8s are two folders)
//!     review.md        the header and the summary (format)
//!     comments.md      every chain (format::comments)
//!     rounds/1.json    what round 1 is: its commit, or for a round that stored its change, its base
//!     rounds/1.diff    the change it stored, for such a round only
//! ```
//!
//! A review is held in ADR-018's model ([`ReviewRecord`]) and served in atm's shapes ([`crate::wire`]), as the memory
//! store holds it; a folder an older atm wrote is read once `atm db migrate` converted it ([`FileStore::migrate_folders`]),
//! and reported until then. A new review's number comes from a counter the clone's worktrees share (`<git common
//! dir>/atm/reviews/`, the task folder's `reviews/` outside git), so two worktrees never take the same one. Two reviews
//! with one number (made in two clones, then merged) are `CR-8.1` and `CR-8.2`, in the order they were created (then by
//! UUID, so every clone agrees); `CR-8` then names both. Each review has its own lock (`atm-fs`'s), and every file is
//! written whole, through a temporary file renamed into place. Nothing is read or written through a symlink (I6).

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use atm_common::home::write_text_atomic;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Error, Instant, ObjectId, PathText, Result, TaskHandle};

use crate::code_review::{
    CommentKind, Markdown, ReviewIdentity, ReviewModel, ReviewTitle, Rewrite, RoundNumber,
};
use crate::model::{
    Actor, Anchor, Chain, Comment, CommentId, Patch, Review, ReviewHeader, ReviewId, ReviewRef,
    Round, Status, Takeover,
};
use crate::store::{
    ChainRevision, CommentFilter, HeaderRevision, NewLiveReview, NewReview, NewRound, ReviewEntry,
    ReviewFilter, ReviewStore, RewriteRecording, RoundRevision, UnreadableReview,
};
use format::comments::CommentsFile;
use format::{FolderText, ReviewRecord, RoundFile};

pub mod convert;
pub mod format;
mod migration;

/// The folder of reviews in the task folder.
pub const REVIEWS_DIR: &str = "reviews";
/// The folder of the history rewrites atm recorded, in the task folder: `<old head>-<new head>.json` each (ADR-018 §7).
pub const REWRITES_DIR: &str = "rewrites";
/// A review folder's header and summary.
pub const REVIEW_FILE: &str = "review.md";
/// A review folder's comments.
pub const COMMENTS_FILE: &str = "comments.md";
const ROUNDS_DIR: &str = "rounds";
const COUNTER_FILE: &str = "counter.json";

/// `counter.json`: the number the next review takes, shared by the clone's worktrees. One that isn't a number reads
/// as none (the reviews there count instead).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct ReviewCounter {
    #[serde(default, deserialize_with = "atm_common::lenient")]
    next_number: Option<u32>,
}

/// The refusal of a folder an older atm wrote, until `atm db migrate` converts it (CR-520 c15).
const OLDER_ATM: &str = "written by an older atm: run `atm db migrate`";

/// A review as the folder holds it: its folder, and the review, under the reference it is served by (`CR-8.1` where
/// two share a number).
#[derive(Debug, Clone)]
struct StoredReview {
    folder: PathBuf,
    record: ReviewRecord,
}

impl StoredReview {
    fn identity(&self) -> &ReviewIdentity {
        self.record.review.identity()
    }

    fn reference(&self) -> &ReviewRef {
        &self.identity().reference
    }

    /// The review as served, in atm's shapes.
    fn served(&self) -> Review {
        crate::wire::review(&self.record.review)
    }

    /// What `atm doctor` says about it: a line per line of `comments.md` atm couldn't read.
    fn problems(&self) -> Vec<String> {
        CommentsFile {
            chains: Vec::new(),
            unread: self.record.unread.clone(),
        }
        .problems()
    }
}

/// A project's reviews in its task folder, stamped by its clock's time.
#[derive(Clone)]
pub struct FileStore {
    reviews_dir: PathBuf,
    /// The folder of the counter of review numbers, found when a review is first numbered: finding it runs git, which
    /// a store opened only to be read never needs
    counter_dir: Arc<OnceLock<PathBuf>>,
    /// What stamps its changes: the runtime's (ATM-987: a fixed one in the unit tests, never the system's below the
    /// runtime); none for a store opened only to be read
    clock: Option<Arc<dyn atm_common::Clock>>,
    /// The git it asks for the clone's common folder, to number a review: the runtime's (ATM-987: a scripted one in
    /// the unit tests, never the machine's below the runtime); none for a store opened only to be read
    git: Option<atm_fs::git::Git>,
}

impl std::fmt::Debug for FileStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileStore")
            .field("reviews_dir", &self.reviews_dir)
            .field("counter_dir", &self.counter_dir.get())
            .finish_non_exhaustive()
    }
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| Error::failed(format!("{}: {e}", path.shown()))
}

fn is_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// A file of a review's folder, read only if it is a regular file (never through a symlink, I6); none when missing.
fn read_file(path: &Path) -> Result<Option<String>> {
    if is_symlink(path) {
        return Err(Error::Refused(format!(
            "{} is a symlink; atm reads only regular files there",
            path.shown()
        )));
    }
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(path)(e)),
    }
}

/// `CR-<n>-<4 hex>`: the number, if a folder name is a review's.
fn folder_number(name: &str) -> Option<u32> {
    let (number, tag) = name.strip_prefix("CR-")?.split_once('-')?;
    (tag.len() == 4
        && tag
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
    .then(|| number.parse().ok())
    .flatten()
}

/// The folder a new review gets: its number and the last four hex digits of its UUID (v7's random end).
fn folder_name(number: u32, id: &ReviewId) -> String {
    format!("CR-{number}-{}", id_tag(&id.0))
}

/// The name of the folder the review `header` is of, in [`REVIEWS_DIR`] (ATM-1159: read from a commit, not the disk).
#[must_use]
pub fn folder_name_of(header: &ReviewHeader) -> String {
    folder_name(header.number, &header.id)
}

/// The file of the review `header` is of that keeps its header, from the top of a working copy whose task folder is
/// `task_dir`.
fn header_file_in(task_dir: &str, header: &ReviewHeader) -> String {
    format!(
        "{task_dir}/{REVIEWS_DIR}/{}/{REVIEW_FILE}",
        folder_name_of(header)
    )
}

/// The review `review` is, as the commit `tip` has its files, when they differ there from `base`'s (ATM-1159: a watch
/// reads a shared branch's fetched tip, nothing merged); its rounds are `review`'s. None when its files are the same,
/// when `tip` has no header for it, or when that header can't be read.
#[must_use]
fn as_committed(
    vcs: &atm_vcs::Vcs,
    review: &Review,
    base: &ObjectId,
    tip: &ObjectId,
) -> Option<Review> {
    use atm_vcs::Rev;
    let header_file = header_file_in(atm_common::TASK_DIR, &review.header);
    let folder = header_file.strip_suffix(&format!("/{REVIEW_FILE}"))?;
    let comments_file = format!("{folder}/{COMMENTS_FILE}");
    let blob = |at: &ObjectId, path: &str| vcs.blob_in(&Rev::of(at), path).map(|(_, id)| id);
    let moved = [&header_file, &comments_file]
        .into_iter()
        .any(|path| blob(tip, path) != blob(base, path));
    if !moved {
        return None;
    }
    let text = |path: &str| {
        let bytes = vcs.blob_bytes(&Rev::of(&blob(tip, path)?)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    // Its rounds as the tip has them, 1 up to the first it hasn't: what its chains were made in
    let mut rounds = Vec::new();
    let mut number = RoundNumber::FIRST;
    while let Some(json) = text(&format!("{folder}/{ROUNDS_DIR}/{number}.json")) {
        rounds.push(RoundFile {
            number,
            json,
            diff: text(&format!("{folder}/{ROUNDS_DIR}/{number}.diff")),
        });
        number = number.next();
    }
    let mut record = format::read(&FolderText {
        review_md: text(&header_file)?,
        comments_md: text(&comments_file).unwrap_or_default(),
        rounds,
    })
    .ok()?;
    record.review.refer_to_as(review.header.reference.clone());
    let mut read = crate::wire::review(&record.review);
    read.rounds.clone_from(&review.rounds);
    Some(read)
}

/// The last four hex digits of an ID, lowercase: the end of its review's folder name.
fn id_tag(id: &str) -> String {
    let hex: String = id
        .chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    hex[hex.len().saturating_sub(4)..].to_string()
}

/// What names a review's folders: the number of `CR-8` and `CR-8.2`, or the end of an ID.
#[derive(Debug, PartialEq, Eq)]
enum ReviewKey {
    Number(u32),
    IdTag(String),
}

/// The key of a reference: `CR-<n>` or `CR-<n>.<k>` by its number, anything else with four hex digits as an ID; none
/// for the rest (read from every folder).
fn review_key(reference: &ReviewRef) -> Option<ReviewKey> {
    if let Some(rest) = reference.0.strip_prefix("CR-") {
        let (number, nth) = rest
            .split_once('.')
            .map_or((rest, None), |(n, k)| (n, Some(k)));
        let numbered = number.bytes().all(|b| b.is_ascii_digit())
            && nth.is_none_or(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()));
        return numbered
            .then(|| number.parse().ok().map(ReviewKey::Number))
            .flatten();
    }
    let tag = id_tag(&reference.0);
    (tag.len() == 4).then_some(ReviewKey::IdTag(tag))
}

/// Give each review its reference: `CR-n`, or `CR-n.1`, `CR-n.2`, … when several share n (by creation, then UUID).
fn number_references(held: &mut [StoredReview]) {
    held.sort_by(|a, b| {
        let key = |h: &StoredReview| {
            let identity = h.identity().clone();
            (identity.number, h.record.data().created, identity.id)
        };
        key(a).cmp(&key(b))
    });
    let mut at = 0;
    while at < held.len() {
        let number = held[at].identity().number;
        let same = held[at..]
            .iter()
            .take_while(|h| h.identity().number == number)
            .count();
        for (i, h) in held[at..at + same].iter_mut().enumerate() {
            h.record.review.refer_to_as(if same == 1 {
                ReviewRef::numbered(number)
            } else {
                ReviewRef(format!("CR-{number}.{}", i + 1))
            });
        }
        at += same;
    }
}

impl FileStore {
    /// The reviews of the project whose task folder is `task_dir` (`.agentic-task-manager`), to read; one that changes
    /// them needs its clock ([`Self::with_clock`]), and one that numbers new reviews its git too ([`Self::with_git`]).
    ///
    /// # Errors
    /// The task folder, or its `reviews/`, is a symlink (I6).
    pub fn open(task_dir: &Path) -> Result<Self> {
        let reviews_dir = task_dir.join(REVIEWS_DIR);
        for path in [task_dir, reviews_dir.as_path()] {
            if is_symlink(path) {
                return Err(Error::Refused(format!(
                    "{} is a symlink; atm keeps reviews only in a real folder",
                    path.shown()
                )));
            }
        }
        Ok(Self {
            reviews_dir,
            counter_dir: Arc::default(),
            clock: None,
            git: None,
        })
    }

    /// The same store, asking `git` where the clone keeps the counter of review numbers: the runtime's.
    #[must_use]
    pub fn with_git(mut self, git: atm_fs::git::Git) -> Self {
        self.git = Some(git);
        self
    }

    /// The same store, stamping by `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn atm_common::Clock>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// The folder of the counter the clone's worktrees share (`<git common dir>/atm/reviews/`), the reviews' folder
    /// outside git: found the first time it is needed.
    ///
    /// # Errors
    /// A store opened only to be read, without its git: it can't know where the clone counts.
    fn counter_dir(&self) -> Result<&Path> {
        if let Some(found) = self.counter_dir.get() {
            return Ok(found);
        }
        let git = self.git.as_ref().ok_or_else(|| {
            Error::failed("this review store was opened to read: it numbers no review")
        })?;
        let common = git.where_in("--git-common-dir", self.project_root());
        Ok(self
            .counter_dir
            .get_or_init(|| self.counter_dir_in(common.as_deref())))
    }

    /// The time a change is stamped with: its clock's.
    ///
    /// # Errors
    /// A store opened only to be read, without its clock: it stamps no change.
    fn now(&self) -> Result<atm_common::Instant> {
        let clock = self.clock.as_ref().ok_or_else(|| {
            Error::failed("this review store was opened to read: it stamps no change")
        })?;
        Ok(clock.now())
    }

    /// The folder of the recorded rewrites, beside the reviews' in the task folder.
    fn rewrites_dir(&self) -> PathBuf {
        self.reviews_dir
            .parent()
            .unwrap_or(&self.reviews_dir)
            .join(REWRITES_DIR)
    }

    /// The project's folder: the task folder's.
    fn project_root(&self) -> &Path {
        let task_dir = self.reviews_dir.parent().unwrap_or(&self.reviews_dir);
        task_dir.parent().unwrap_or(task_dir)
    }

    /// The counter's folder, given git's common folder of the clone (as `git rev-parse --git-common-dir` names it,
    /// from the project's folder): `atm/reviews/` in it; outside git, the reviews' own folder.
    fn counter_dir_in(&self, common: Option<&str>) -> PathBuf {
        match common {
            Some(common) => self
                .project_root()
                .join(common)
                .join("atm")
                .join(REVIEWS_DIR),
            None => self.reviews_dir.clone(),
        }
    }

    /// The folder the reviews are in.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.reviews_dir
    }

    /// The folder of the review `header` is of, in [`FileStore::folder`] (whether or not it exists).
    #[must_use]
    pub fn folder_of(&self, header: &ReviewHeader) -> PathBuf {
        self.reviews_dir
            .join(folder_name(header.number, &header.id))
    }

    /// The file the review `header` is of keeps its header in, from its working copy's top (`/` between its parts, as
    /// git names files).
    fn header_file(&self, header: &ReviewHeader) -> Option<String> {
        let task_dir = self.reviews_dir.parent()?.file_name()?.to_string_lossy();
        Some(header_file_in(&task_dir, header))
    }

    /// The commit that added the review `header` is of, in the history of the worktree holding it: this one's, else
    /// the first other worktree with its folder. None without the runtime's git, or for a review never committed.
    fn added_in(&self, header: &ReviewHeader) -> Option<ObjectId> {
        let git = self.git.clone()?;
        let others = self.other_copies();
        let holder = std::iter::once(self)
            .chain(others.iter().map(|(copy, _)| copy))
            .find(|copy| copy.folder_of(header).is_dir())?;
        holder.added_in_history(&atm_vcs::Vcs::git(holder.copy_root()?, git), header)
    }

    /// The first commit of `vcs`'s history to have the review `header` is of in this store's folder, named as git
    /// names it.
    fn added_in_history(&self, vcs: &atm_vcs::Vcs, header: &ReviewHeader) -> Option<ObjectId> {
        vcs.first_commit_adding(&self.header_file(header)?)
    }

    /// The first round of the review `header` is of, as its folder has it; none when it has no readable one (ATM-630:
    /// the commit it was made at says which task its keys meant then).
    #[must_use]
    pub fn first_round(&self, header: &ReviewHeader) -> Option<Round> {
        Self::read_review(&self.folder_of(header))
            .ok()?
            .served()
            .rounds
            .into_iter()
            .find(|r| r.number == 1)
    }

    /// One review's folder as text: `review.md`, `comments.md` (none is empty) and each round's files. Its rounds are
    /// `rounds/<N>.json`, each with its `rounds/<N>.diff` if it stored its change; anything else there is no round.
    ///
    /// # Errors
    /// A symlink (I6), no `review.md`, or a file that can't be read.
    fn read_text(folder: &Path) -> Result<FolderText> {
        if is_symlink(folder) {
            return Err(Error::Refused(format!(
                "{} is a symlink; atm reads reviews only from real folders",
                folder.shown()
            )));
        }
        let review_md = read_file(&folder.join(REVIEW_FILE))?
            .ok_or_else(|| Error::failed(format!("{} has no {REVIEW_FILE}", folder.shown())))?;
        let comments_md = read_file(&folder.join(COMMENTS_FILE))?.unwrap_or_default();
        let rounds_dir = folder.join(ROUNDS_DIR);
        if is_symlink(&rounds_dir) {
            return Err(Error::Refused(format!(
                "{} is a symlink",
                rounds_dir.shown()
            )));
        }
        let mut rounds = Vec::new();
        for entry in std::fs::read_dir(&rounds_dir)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(number) = name
                .strip_suffix(".json")
                .and_then(|n| n.parse().ok())
                .and_then(RoundNumber::new)
            else {
                continue;
            };
            rounds.push(RoundFile {
                number,
                json: read_file(&entry.path())?.unwrap_or_default(),
                diff: read_file(&rounds_dir.join(format!("{number}.diff")))?,
            });
        }
        rounds.sort_by_key(|r| r.number);
        Ok(FolderText {
            review_md,
            comments_md,
            rounds,
        })
    }

    /// One review's folder, read in ADR-018's format; its reference is `CR-<number>` until [`number_references`].
    ///
    /// # Errors
    /// What [`Self::read_text`] refuses; a folder an older atm wrote, until `atm db migrate` converts it; a folder
    /// whose files [`format::read`] can't read.
    fn read_review(folder: &Path) -> Result<StoredReview> {
        let text = Self::read_text(folder)?;
        if format::is_older(&text.review_md) {
            return Err(Error::failed(format!("{}: {OLDER_ATM}", folder.shown())));
        }
        let record =
            format::read(&text).map_err(|e| Error::failed(format!("{}: {e}", folder.shown())))?;
        Ok(StoredReview {
            folder: folder.to_path_buf(),
            record,
        })
    }

    /// Every review, with its reference given, what couldn't be read (a line each), and the reviews that couldn't.
    fn read_all(&self) -> Result<(Vec<StoredReview>, Vec<String>, Vec<UnreadableReview>)> {
        self.read_folders(|_| true)
    }

    /// The review folders' names and numbers, none of them read.
    fn folder_names(&self) -> Result<Vec<(String, u32)>> {
        let entries = match std::fs::read_dir(&self.reviews_dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io(&self.reviews_dir)(e)),
        };
        Ok(entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                folder_number(&name).map(|number| (name, number))
            })
            .collect())
    }

    /// The reviews whose folder numbers `pick` takes, read, as [`Self::read_all`] gives them. A reference counts only
    /// the reviews of its number (`CR-8.1`, `CR-8.2`), so taking every folder of a number gives the references a
    /// full read does.
    fn read_folders(
        &self,
        pick: impl Fn(u32) -> bool,
    ) -> Result<(Vec<StoredReview>, Vec<String>, Vec<UnreadableReview>)> {
        let mut held = Vec::new();
        let mut problems = Vec::new();
        let mut unreadable = Vec::new();
        for (name, number) in self.folder_names()? {
            if !pick(number) {
                continue;
            }
            match Self::read_review(&self.reviews_dir.join(&name)) {
                Ok(review) => {
                    problems.extend(
                        review
                            .problems()
                            .into_iter()
                            .map(|p| format!("{name}: {p}")),
                    );
                    held.push(review);
                }
                Err(e) => {
                    problems.push(format!("{name}: {e}"));
                    unreadable.push(UnreadableReview {
                        name,
                        reference: format!("CR-{number}"),
                        problem: e.to_string(),
                    });
                }
            }
        }
        number_references(&mut held);
        unreadable.sort_by(|a, b| a.name.cmp(&b.name));
        Ok((held, problems, unreadable))
    }

    /// The reviews' folders atm can't read, by folder (ATM-617: `atm review list` and the Reviews tab list them).
    ///
    /// # Errors
    /// The reviews' folder can't be read.
    pub fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
        Ok(self.read_all()?.2)
    }

    /// What the reviews' files hold that atm can't read: for `atm doctor`.
    ///
    /// # Errors
    /// The reviews' folder can't be read.
    pub fn problems(&self) -> Result<Vec<String>> {
        Ok(self.read_all()?.1)
    }

    /// Every review the folder can read, whole, with its comments (ATM-606: what waits on the user, in one read
    /// rather than a read per review).
    ///
    /// # Errors
    /// The reviews' folder can't be read.
    pub fn reviews(&self) -> Result<Vec<Review>> {
        Ok(self
            .read_all()?
            .0
            .iter()
            .map(StoredReview::served)
            .collect())
    }

    /// What the reviews are at, without reading one (ATM-606, for a summary's cache and its `ETag`): made of how many
    /// files the reviews' folders hold and the latest modification among them in nanoseconds. Every change to a
    /// review writes one of its files (`review.md`, `comments.md`, a round's), so a change moves one or the other.
    #[must_use]
    pub fn revision(&self) -> atm_common::Revision {
        let (mut files, mut latest) = (0u64, 0u128);
        let mut look = |dir: &Path| {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let Ok(meta) = entry.metadata() else { continue };
                files += 1;
                let at = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                latest = latest.max(at);
            }
        };
        for entry in std::fs::read_dir(&self.reviews_dir)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                look(&path);
                look(&path.join("rounds"));
            }
        }
        atm_common::Revision::of_folder(files, latest)
    }

    /// The review a reference names, as the folder holds it: read from the folders its key names (ATM-1113), so its
    /// cost doesn't grow with the number of reviews; from every folder only when those hold no such review.
    fn find(&self, reference: &ReviewRef) -> Result<StoredReview> {
        let numbers: Vec<u32> = match review_key(reference) {
            Some(ReviewKey::Number(n)) => vec![n],
            Some(ReviewKey::IdTag(tag)) => self
                .folder_names()?
                .into_iter()
                .filter(|(name, _)| name.ends_with(&format!("-{tag}")))
                .map(|(_, number)| number)
                .collect(),
            None => Vec::new(),
        };
        if !numbers.is_empty() {
            // Every folder of those numbers is read: a clash or an unreadable folder there is the answer a full read
            // gives too; only none found looks further
            match Self::find_in(reference, self.read_folders(|n| numbers.contains(&n))?) {
                Err(Error::NotFound(_)) => {}
                answer => return answer,
            }
        }
        Self::find_in(reference, self.read_all()?)
    }

    /// The review a reference names among `read` (reviews, problems, unreadable folders).
    fn find_in(
        reference: &ReviewRef,
        (held, _, unreadable): (Vec<StoredReview>, Vec<String>, Vec<UnreadableReview>),
    ) -> Result<StoredReview> {
        if let Some(found) = held
            .iter()
            .find(|h| h.reference() == reference || h.identity().id.0 == reference.0)
        {
            return Ok(found.clone());
        }
        // `CR-8` when CR-8.1 and CR-8.2 share the number
        let prefix = format!("{}.", reference.0);
        let clashing: Vec<&StoredReview> = held
            .iter()
            .filter(|h| h.reference().0.starts_with(&prefix))
            .collect();
        if clashing.is_empty() {
            // A review whose folder atm can't read says why, rather than that there is none (ATM-659: a round refused)
            if let Some(bad) = unreadable.iter().find(|u| u.reference == reference.0) {
                return Err(Error::failed(format!(
                    "{reference} can't be read: {}",
                    bad.problem
                )));
            }
            return Err(Error::NotFound(format!("no review {reference}")));
        }
        let names: Vec<String> = clashing
            .iter()
            .map(|h| format!("{} ({})", h.reference(), h.record.data().title.as_str()))
            .collect();
        Err(Error::Invalid(format!(
            "{reference} is {} reviews: {} (two clones took the number; name one)",
            clashing.len(),
            names.join(", ")
        )))
    }

    fn by_id(&self, id: &ReviewId) -> Result<StoredReview> {
        self.find(&ReviewRef(id.0.clone()))
    }

    /// The working copy whose task folder holds these reviews: `<copy>/<task folder>/reviews`.
    fn copy_root(&self) -> Option<&Path> {
        self.reviews_dir.parent()?.parent()
    }

    /// The reviews the clone's other worktrees hold (ATM-775: a review opened in another worktree is that worktree's
    /// until it is merged), each with the branch checked out there: read only, never written through. Read from the
    /// git folder ([`atm_fs::git::worktrees`]); a worktree whose reviews can't be opened is passed over.
    fn other_copies(&self) -> Vec<(Self, Option<atm_common::BranchName>)> {
        let Some(root) = self.copy_root() else {
            return Vec::new();
        };
        let own = atm_common::pathtext::real(root);
        atm_fs::git::worktrees(root)
            .into_iter()
            .filter(|tree| atm_common::pathtext::real(&tree.folder) != own)
            .filter_map(|tree| {
                let mut store = Self::open(&tree.folder.join(atm_common::TASK_DIR)).ok()?;
                store.git.clone_from(&self.git);
                Some((store, tree.branch))
            })
            .collect()
    }

    /// The review `reference` names, from these reviews, else from the first other worktree that holds it.
    fn find_anywhere(&self, reference: &ReviewRef) -> Result<StoredReview> {
        match self.find(reference) {
            Err(Error::NotFound(why)) => self
                .other_copies()
                .iter()
                .find_map(|(copy, _)| copy.find(reference).ok())
                .ok_or(Error::NotFound(why)),
            answer => answer,
        }
    }

    /// Writes a review's files from its record, each whole: each round not written yet (rounds never change once
    /// added), then `comments.md`, then `review.md`. A round's diff, when it stored its change, is written before its
    /// JSON, which makes it a round (ATM-674, audit R10): stopped between the two, a diff no round names is left, never
    /// a round without its diff. A commit round is its JSON alone (ADR-018 §7).
    fn write_review(held: &StoredReview) -> Result<()> {
        let text = format::write(&held.record)?;
        let rounds_dir = held.folder.join(ROUNDS_DIR);
        for round in &text.rounds {
            let json_path = rounds_dir.join(format!("{}.json", round.number));
            if is_symlink(&json_path) || json_path.exists() {
                continue;
            }
            std::fs::create_dir_all(&rounds_dir).map_err(io(&rounds_dir))?;
            if let Some(diff) = &round.diff {
                let diff_path = rounds_dir.join(format!("{}.diff", round.number));
                write_text_atomic(&diff_path, diff).map_err(io(&diff_path))?;
            }
            write_text_atomic(&json_path, &round.json).map_err(io(&json_path))?;
        }
        let comments_path = held.folder.join(COMMENTS_FILE);
        write_text_atomic(&comments_path, &text.comments_md).map_err(io(&comments_path))?;
        let review_path = held.folder.join(REVIEW_FILE);
        write_text_atomic(&review_path, &text.review_md).map_err(io(&review_path))
    }

    /// Change one review under its lock: read again there, apply `edit` (given the time it is stamped with), mark it
    /// updated, write it; a refused edit writes nothing. What `edit` gave, and the review as written, served.
    fn change<T>(
        &self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, Instant) -> Result<T>,
    ) -> Result<(T, Review)> {
        let now = self.now()?;
        let found = self.by_id(id)?;
        let _lock = atm_fs::lock::lock(&found.folder, None)?;
        let mut held = Self::read_review(&found.folder)?;
        held.record.review.refer_to_as(found.reference().clone());
        let out = edit(&mut held.record, now)?;
        held.record.data_mut().updated = now;
        Self::write_review(&held)?;
        Ok((out, held.served()))
    }

    /// A change to a review's header, as [`Self::change`] makes it; the header and version it left.
    fn change_header(
        &self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord) -> Result<()>,
    ) -> Result<HeaderRevision> {
        let ((), review) = self.change(id, |record, _| edit(record))?;
        Ok(HeaderRevision::of(&review))
    }

    /// A change to a comment, as [`Self::change`] makes it, `edit` giving the comment it wrote; that comment's chain
    /// and the version it left.
    fn change_chain(
        &self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, Instant) -> Result<CommentId>,
    ) -> Result<ChainRevision> {
        let (comment, review) = self.change(id, edit)?;
        ChainRevision::of(&review, comment)
    }

    /// The next number, from the counter the clone's worktrees share, never below what this folder already has.
    fn take_number(&self) -> Result<u32> {
        let counter_dir = self.counter_dir()?;
        std::fs::create_dir_all(counter_dir).map_err(io(counter_dir))?;
        let _lock = atm_fs::lock::lock(counter_dir, None)?;
        let path = counter_dir.join(COUNTER_FILE);
        let counted = atm_fs::read_json::<ReviewCounter>(&path)
            .and_then(|counter| counter.next_number)
            .unwrap_or(1);
        let here = std::fs::read_dir(&self.reviews_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| folder_number(&e.file_name().to_string_lossy()))
            .max()
            .map_or(1, |n| n + 1);
        let number = counted.max(here);
        let next = ReviewCounter {
            next_number: Some(number + 1),
        };
        let text = serde_json::to_string(&next).map_err(|e| Error::failed(e.to_string()))? + "\n";
        write_text_atomic(&path, &text).map_err(io(&path))?;
        Ok(number)
    }

    /// A new review's folder: its next number and a new ID, and the review `open` makes of them and the time (with its
    /// first round, or none for a live review, ATM-1123). One `open` refuses has no folder.
    fn write_new(
        &mut self,
        open: impl FnOnce(ReviewId, u32, Instant) -> Result<ReviewRecord>,
    ) -> Result<ReviewHeader> {
        let now = self.now()?;
        let number = self.take_number()?;
        let id = ReviewId::new();
        let record = open(id.clone(), number, now)?;
        let folder = self.reviews_dir.join(folder_name(number, &id));
        std::fs::create_dir_all(&folder).map_err(io(&folder))?;
        let _lock = atm_fs::lock::lock(&folder, None)?;
        let held = StoredReview { folder, record };
        Self::write_review(&held)?;
        Ok(held.served().header)
    }
}

impl ReviewStore for FileStore {
    // Its folder read once for all of them, and its stamp from the files' times: the store's own ways
    fn reviews(&self) -> Result<Vec<Review>> {
        FileStore::reviews(self)
    }

    fn problems(&self) -> Result<Vec<String>> {
        FileStore::problems(self)
    }

    fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
        FileStore::unreadable(self)
    }

    fn first_round(&self, header: &ReviewHeader) -> Option<Round> {
        FileStore::first_round(self, header)
    }

    fn revision(&self) -> atm_common::Revision {
        FileStore::revision(self)
    }

    fn added_in(&self, header: &ReviewHeader) -> Option<ObjectId> {
        FileStore::added_in(self, header)
    }

    fn as_committed(
        &self,
        vcs: &atm_vcs::Vcs,
        review: &Review,
        base: &ObjectId,
        tip: &ObjectId,
    ) -> Option<Review> {
        as_committed(vcs, review, base, tip)
    }

    // Its own reviews first, on the branch checked out here, then each other worktree's not listed yet, on its branch
    fn listed(&self, filter: &ReviewFilter) -> Result<Vec<ReviewEntry>> {
        let here = self.copy_root().and_then(atm_fs::git::checked_out_branch);
        let mut found: Vec<ReviewEntry> = self
            .list_reviews(filter)?
            .into_iter()
            .map(|header| ReviewEntry {
                header,
                branch: here.clone(),
            })
            .collect();
        for (copy, branch) in self.other_copies() {
            let Ok(headers) = copy.list_reviews(filter) else {
                continue;
            };
            for header in headers {
                if !found.iter().any(|f| f.header.id == header.id) {
                    found.push(ReviewEntry {
                        header,
                        branch: branch.clone(),
                    });
                }
            }
        }
        Ok(found)
    }

    fn list_reviews(&self, filter: &ReviewFilter) -> Result<Vec<ReviewHeader>> {
        let (held, ..) = self.read_all()?;
        let mut headers: Vec<ReviewHeader> = held
            .iter()
            .map(|h| h.served().header)
            .filter(|h| filter.statuses.is_empty() || filter.statuses.contains(&h.status))
            .filter(|h| filter.task.as_ref().is_none_or(|t| h.tasks.contains(t)))
            .collect();
        headers.sort_by(|a, b| (&b.created, &b.id).cmp(&(&a.created, &a.id)));
        Ok(headers)
    }

    fn get_review(&self, reference: &ReviewRef) -> Result<Review> {
        self.find_anywhere(reference).map(|held| held.served())
    }

    fn review(&self, reference: &ReviewRef) -> Result<ReviewModel> {
        self.find_anywhere(reference).map(|held| held.record.review)
    }

    fn create_review(&mut self, new: NewReview) -> Result<ReviewHeader> {
        self.write_new(|id, number, at| ReviewRecord::opened(&new, id, number, at))
    }

    fn create_live_review(&mut self, new: NewLiveReview) -> Result<ReviewHeader> {
        self.write_new(|id, number, at| Ok(ReviewRecord::opened_live(&new, id, number, at)))
    }

    fn set_status(&mut self, id: &ReviewId, status: Status, _by: &Actor) -> Result<HeaderRevision> {
        self.change_header(id, |record| {
            record.data_mut().status = status;
            Ok(())
        })
    }

    fn edit_summary(
        &mut self,
        id: &ReviewId,
        title: &str,
        summary: &str,
    ) -> Result<HeaderRevision> {
        self.change_header(id, |record| {
            let data = record.data_mut();
            data.title = ReviewTitle::new(title);
            data.summary = Markdown::new(summary);
            Ok(())
        })
    }

    fn set_tasks(&mut self, id: &ReviewId, tasks: Vec<TaskHandle>) -> Result<HeaderRevision> {
        self.change_header(id, |record| record.set_covers(tasks))
    }

    fn set_author(&mut self, id: &ReviewId, author: &Actor) -> Result<HeaderRevision> {
        self.change_header(id, |record| {
            record.data_mut().author = Some(author.clone());
            Ok(())
        })
    }

    fn take_over(&mut self, id: &ReviewId, takeover: &Takeover) -> Result<HeaderRevision> {
        self.change_header(id, |record| {
            record.data_mut().worker = Some(takeover.clone());
            Ok(())
        })
    }

    fn set_baseline(&mut self, id: &ReviewId, baseline: &ObjectId) -> Result<HeaderRevision> {
        self.change_header(id, |record| record.set_baseline(baseline))
    }

    fn add_round(&mut self, id: &ReviewId, round: NewRound) -> Result<RoundRevision> {
        let (_, review) = self.change(id, |record, at| record.add_round(&round, at))?;
        RoundRevision::of_last(&review)
    }

    // A round that stored its change has it; a commit round's is derived from its commits, by whoever shows it
    fn round_diff(&self, id: &ReviewId, round: u32) -> Result<Patch> {
        self.by_id(id)?
            .record
            .stored_change(round)
            .ok_or_else(|| Error::NotFound(format!("no stored diff for round {round}")))
    }

    fn list_comments(&self, id: &ReviewId, filter: &CommentFilter) -> Result<Vec<Chain>> {
        Ok(self.by_id(id)?.served().chains_by(filter))
    }

    fn get_comment(&self, id: &ReviewId, comment: &CommentId) -> Result<Comment> {
        self.by_id(id)?.served().comment_owned(comment)
    }

    fn add_comment(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, at| {
            record.add_chain(&anchor, CommentKind::Remark, body, (by, at))
        })
    }

    fn add_poke(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, at| {
            record.add_chain(&anchor, CommentKind::Poke, body, (by, at))
        })
    }

    fn reply(
        &mut self,
        id: &ReviewId,
        to: &CommentId,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, at| record.reply(to, body, (by, at)))
    }

    fn edit_comment(
        &mut self,
        id: &ReviewId,
        comment: &CommentId,
        body: &str,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, _| {
            record.edit(comment, body)?;
            Ok(comment.clone())
        })
    }

    fn resolve(
        &mut self,
        id: &ReviewId,
        top_level: &CommentId,
        resolved: bool,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, at| {
            record.resolve(top_level, resolved, (by, at))?;
            Ok(top_level.clone())
        })
    }

    fn set_origin(
        &mut self,
        id: &ReviewId,
        chain: &atm_common::review::ChainId,
        origin: atm_common::review::BlameOrigin,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, _| record.set_origin(chain, &origin))
    }

    fn record_rewrite(&mut self, rewrite: &Rewrite) -> Result<RewriteRecording> {
        let dir = self.rewrites_dir();
        let path = dir.join(format!("{}.json", rewrite.id().as_str()));
        if is_symlink(&path) || path.exists() {
            return Ok(RewriteRecording::AlreadyRecorded);
        }
        std::fs::create_dir_all(&dir).map_err(io(&dir))?;
        let json =
            serde_json::to_string_pretty(rewrite).map_err(|e| Error::failed(e.to_string()))? + "\n";
        write_text_atomic(&path, &json).map_err(io(&path))?;
        Ok(RewriteRecording::Recorded)
    }

    fn rewrites(&self) -> Result<Vec<Rewrite>> {
        let dir = self.rewrites_dir();
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io(&dir)(e)),
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        paths.sort();
        Ok(paths
            .iter()
            .filter_map(|path| read_file(path).ok().flatten())
            .filter_map(|text| serde_json::from_str(&text).ok())
            .collect())
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        std::fs::create_dir_all(&self.reviews_dir).map_err(io(&self.reviews_dir))?;
        atm_fs::watch::watch_tree(std::slice::from_ref(&self.reviews_dir), on_change)
    }

    fn convert_older(&mut self, vcs: &atm_vcs::Vcs) -> Result<Vec<crate::store::ReviewConversion>> {
        self.migrate_folders(&**vcs)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
