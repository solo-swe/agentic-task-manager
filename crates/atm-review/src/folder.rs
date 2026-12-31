use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use atm_common::home::write_text_atomic;
use atm_common::review::ChainId;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Error, Instant, ObjectId, PathText, Result, TaskHandle};

use crate::code_review::{
    Anchor, ChainPlace, CodeReview, CommentContent, CommitId, LiveReview, ReviewData,
    ReviewIdentity, ReviewModel, Rewrite, RoundContent, RoundNumber,
};
use crate::model::{Actor, CommentId, ReviewId, ReviewRef};
use crate::store::{
    ChainRevision, ReviewEntry, ReviewFilter, ReviewRevision, ReviewStore, RewriteRecording,
    RoundRevision, UnreadableReview,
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

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct ReviewCounter {
    #[serde(default, deserialize_with = "atm_common::lenient")]
    next_number: Option<u32>,
}

const OLDER_ATM: &str = "written by an older atm: run `atm db migrate`";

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
    counter_dir: Arc<OnceLock<PathBuf>>,
    clock: Option<Arc<dyn atm_common::Clock>>,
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

fn folder_number(name: &str) -> Option<u32> {
    let (number, tag) = name.strip_prefix("CR-")?.split_once('-')?;
    (tag.len() == 4
        && tag
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
    .then(|| number.parse().ok())
    .flatten()
}

fn folder_name(number: u32, id: &ReviewId) -> String {
    format!("CR-{number}-{}", id_tag(&id.0))
}

/// The name of the folder of the review `review` names, in [`REVIEWS_DIR`] (ATM-1159: read from a commit, not the
/// disk).
#[must_use]
pub fn folder_name_of(review: &ReviewIdentity) -> String {
    folder_name(review.number, &review.id)
}

fn review_file_in(task_dir: &str, review: &ReviewIdentity) -> String {
    format!(
        "{task_dir}/{REVIEWS_DIR}/{}/{REVIEW_FILE}",
        folder_name_of(review)
    )
}

#[must_use]
fn as_committed(
    vcs: &atm_vcs::Vcs,
    review: &ReviewModel,
    base: &ObjectId,
    tip: &ObjectId,
) -> Option<ReviewModel> {
    use atm_vcs::Rev;
    let review_file = review_file_in(atm_common::TASK_DIR, review.identity());
    let folder = review_file.strip_suffix(&format!("/{REVIEW_FILE}"))?;
    let comments_file = format!("{folder}/{COMMENTS_FILE}");
    let blob = |at: &ObjectId, path: &str| vcs.blob_in(&Rev::of(at), path).map(|(_, id)| id);
    let moved = [&review_file, &comments_file]
        .into_iter()
        .any(|path| blob(tip, path) != blob(base, path));
    if !moved {
        return None;
    }
    let mut committed = at_commit(vcs, review, tip)?;
    committed.take_rounds_of(review);
    Some(committed)
}

#[must_use]
fn at_commit(vcs: &atm_vcs::Vcs, review: &ReviewModel, at: &ObjectId) -> Option<ReviewModel> {
    use atm_vcs::Rev;
    let review_file = review_file_in(atm_common::TASK_DIR, review.identity());
    let folder = review_file.strip_suffix(&format!("/{REVIEW_FILE}"))?;
    let comments_file = format!("{folder}/{COMMENTS_FILE}");
    let text = |path: &str| {
        let (_, blob) = vcs.blob_in(&Rev::of(at), path)?;
        let bytes = vcs.blob_bytes(&Rev::of(&blob)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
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
        review_md: text(&review_file)?,
        comments_md: text(&comments_file).unwrap_or_default(),
        rounds,
    })
    .ok()?;
    record
        .review
        .refer_to_as(review.identity().reference.clone());
    Some(record.review)
}

fn id_tag(id: &str) -> String {
    let hex: String = id
        .chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    hex[hex.len().saturating_sub(4)..].to_string()
}

#[derive(Debug, PartialEq, Eq)]
enum ReviewKey {
    Number(u32),
    IdTag(String),
}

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

fn number_references(held: &mut [StoredReview]) {
    held.sort_by(|a, b| {
        let key = |h: &StoredReview| {
            let identity = h.identity().clone();
            (identity.number, h.record.data().created, identity.id)
        };
        key(a).cmp(&key(b))
    });
    let mut reviews: Vec<&mut ReviewModel> =
        held.iter_mut().map(|h| &mut h.record.review).collect();
    crate::store::number_references(&mut reviews);
}

pub(crate) fn reviews_folder(task_dir: &Path) -> Result<PathBuf> {
    let reviews_dir = task_dir.join(REVIEWS_DIR);
    for path in [task_dir, reviews_dir.as_path()] {
        if is_symlink(path) {
            return Err(Error::Refused(format!(
                "{} is a symlink; atm keeps reviews only in a real folder",
                path.shown()
            )));
        }
    }
    Ok(reviews_dir)
}

impl FileStore {
    /// The reviews of the project whose task folder is `task_dir` (`.agentic-task-manager`), to read; one that changes
    /// them needs its clock ([`Self::with_clock`]), and one that numbers new reviews its git too ([`Self::with_git`]).
    ///
    /// # Errors
    /// The task folder, or its `reviews/`, is a symlink (I6).
    pub fn open(task_dir: &Path) -> Result<Self> {
        Ok(Self {
            reviews_dir: reviews_folder(task_dir)?,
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

    fn now(&self) -> Result<atm_common::Instant> {
        let clock = self.clock.as_ref().ok_or_else(|| {
            Error::failed("this review store was opened to read: it stamps no change")
        })?;
        Ok(clock.now())
    }

    fn rewrites_dir(&self) -> PathBuf {
        self.reviews_dir
            .parent()
            .unwrap_or(&self.reviews_dir)
            .join(REWRITES_DIR)
    }

    fn project_root(&self) -> &Path {
        let task_dir = self.reviews_dir.parent().unwrap_or(&self.reviews_dir);
        task_dir.parent().unwrap_or(task_dir)
    }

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

    /// The folder of the review `review` names, in [`FileStore::folder`] (whether or not it exists).
    #[must_use]
    pub fn folder_of(&self, review: &ReviewIdentity) -> PathBuf {
        self.reviews_dir.join(folder_name_of(review))
    }

    fn review_file(&self, review: &ReviewIdentity) -> Option<String> {
        let task_dir = self.reviews_dir.parent()?.file_name()?.to_string_lossy();
        Some(review_file_in(&task_dir, review))
    }

    fn added_in(&self, review: &ReviewIdentity) -> Option<ObjectId> {
        let git = self.git.clone()?;
        let others = self.other_copies();
        let holder = std::iter::once(self)
            .chain(others.iter().map(|(copy, _)| copy))
            .find(|copy| copy.folder_of(review).is_dir())?;
        holder.added_in_history(&atm_vcs::Vcs::git(holder.copy_root()?, git), review)
    }

    fn added_in_history(&self, vcs: &atm_vcs::Vcs, review: &ReviewIdentity) -> Option<ObjectId> {
        vcs.first_commit_adding(&self.review_file(review)?)
    }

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

    fn read_all(&self) -> Result<(Vec<StoredReview>, Vec<String>, Vec<UnreadableReview>)> {
        self.read_folders(|_| true)
    }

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
            match Self::find_in(reference, self.read_folders(|n| numbers.contains(&n))?) {
                Err(Error::NotFound(_)) => {}
                answer => return answer,
            }
        }
        Self::find_in(reference, self.read_all()?)
    }

    fn find_in(
        reference: &ReviewRef,
        (held, _, unreadable): (Vec<StoredReview>, Vec<String>, Vec<UnreadableReview>),
    ) -> Result<StoredReview> {
        let found = crate::store::find_review(
            reference,
            held.iter().map(|h| &h.record.review),
            &unreadable,
        )?
        .identity()
        .id
        .clone();
        held.into_iter()
            .find(|h| h.identity().id == found)
            .ok_or_else(|| Error::NotFound(format!("no review {reference}")))
    }

    fn by_id(&self, id: &ReviewId) -> Result<StoredReview> {
        self.find(&ReviewRef(id.0.clone()))
    }

    fn copy_root(&self) -> Option<&Path> {
        self.reviews_dir.parent()?.parent()
    }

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

    fn change<T>(
        &self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, Instant) -> Result<T>,
    ) -> Result<(T, ReviewModel)> {
        let now = self.now()?;
        let found = self.by_id(id)?;
        let _lock = atm_fs::lock::lock(&found.folder, None)?;
        let mut held = Self::read_review(&found.folder)?;
        held.record.review.refer_to_as(found.reference().clone());
        let out = edit(&mut held.record, now)?;
        held.record.data_mut().updated = now;
        Self::write_review(&held)?;
        Ok((out, held.record.review))
    }

    fn change_header(
        &self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord) -> Result<()>,
    ) -> Result<ReviewRevision> {
        let ((), review) = self.change(id, |record, _| edit(record))?;
        Ok(ReviewRevision::of(&review))
    }

    fn change_chain(
        &self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, Instant) -> Result<CommentId>,
    ) -> Result<ChainRevision> {
        let (comment, review) = self.change(id, edit)?;
        ChainRevision::of(&review, comment)
    }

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

    fn write_new(
        &mut self,
        id: &ReviewId,
        open: impl FnOnce(u32, Instant) -> Result<ReviewRecord>,
    ) -> Result<ReviewModel> {
        let now = self.now()?;
        let number = self.take_number()?;
        let record = open(number, now)?;
        let folder = self.reviews_dir.join(folder_name(number, id));
        std::fs::create_dir_all(&folder).map_err(io(&folder))?;
        let _lock = atm_fs::lock::lock(&folder, None)?;
        let held = StoredReview { folder, record };
        Self::write_review(&held)?;
        Ok(held.record.review)
    }
}

impl ReviewStore for FileStore {
    fn problems(&self) -> Result<Vec<String>> {
        FileStore::problems(self)
    }

    fn sync(
        &self,
        _urgency: atm_common::sync_status::SyncUrgency,
    ) -> Result<atm_common::sync_status::SyncOutcome> {
        Ok(atm_common::sync_status::SyncOutcome::NothingToSync(
            "its review folders go with the project's git pushes and pulls",
        ))
    }

    fn data_files(&self) -> Vec<String> {
        vec![format!("{}/{REVIEWS_DIR}", atm_common::TASK_DIR)]
    }

    fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
        FileStore::unreadable(self)
    }

    fn revision(&self) -> atm_common::Revision {
        FileStore::revision(self)
    }

    fn added_in(&self, review: &ReviewIdentity) -> Option<ObjectId> {
        FileStore::added_in(self, review)
    }

    fn as_committed(
        &self,
        vcs: &atm_vcs::Vcs,
        review: &ReviewModel,
        base: &ObjectId,
        tip: &ObjectId,
    ) -> Option<ReviewModel> {
        as_committed(vcs, review, base, tip)
    }

    fn at_commit(
        &self,
        vcs: &atm_vcs::Vcs,
        review: &ReviewModel,
        at: &ObjectId,
    ) -> Option<ReviewModel> {
        at_commit(vcs, review, at)
    }

    fn listed(&self, filter: &ReviewFilter) -> Result<Vec<ReviewEntry>> {
        let here = self.copy_root().and_then(atm_fs::git::checked_out_branch);
        let mut found: Vec<ReviewEntry> = self
            .list(filter)?
            .into_iter()
            .map(|review| ReviewEntry {
                review,
                branch: here.clone(),
            })
            .collect();
        for (copy, branch) in self.other_copies() {
            let Ok(reviews) = copy.list(filter) else {
                continue;
            };
            for review in reviews {
                if !found
                    .iter()
                    .any(|f| f.review.identity().id == review.identity().id)
                {
                    found.push(ReviewEntry {
                        review,
                        branch: branch.clone(),
                    });
                }
            }
        }
        Ok(found)
    }

    fn branch_of(&self, id: &ReviewId) -> Result<Option<atm_common::BranchName>> {
        Ok(self
            .listed(&ReviewFilter::default())?
            .into_iter()
            .find(|f| f.review.identity().id == *id)
            .and_then(|f| f.branch))
    }

    fn list(&self, filter: &ReviewFilter) -> Result<Vec<ReviewModel>> {
        Ok(crate::store::newest_first(
            filter,
            self.read_all()?
                .0
                .into_iter()
                .map(|held| held.record.review),
        ))
    }

    fn review(&self, reference: &ReviewRef) -> Result<ReviewModel> {
        self.find_anywhere(reference).map(|held| held.record.review)
    }

    fn create_code(&mut self, review: CodeReview, first: RoundContent) -> Result<ReviewModel> {
        self.write_new(&review.identity().id.clone(), |number, at| {
            ReviewRecord::opened(review, first, number, at)
        })
    }

    fn import(&mut self, review: ReviewModel) -> Result<ReviewModel> {
        let identity = review.identity().clone();
        let folder = self.by_id(&identity.id).map_or_else(
            |_| {
                self.reviews_dir
                    .join(folder_name(identity.number, &identity.id))
            },
            |held| held.folder,
        );
        std::fs::create_dir_all(&folder).map_err(io(&folder))?;
        let _lock = atm_fs::lock::lock(&folder, None)?;
        let held = StoredReview {
            folder,
            record: ReviewRecord {
                review,
                unread: Vec::new(),
            },
        };
        Self::write_review(&held)?;
        Ok(held.record.review)
    }

    fn create_live(&mut self, review: LiveReview) -> Result<ReviewModel> {
        self.write_new(&review.identity.id.clone(), |number, at| {
            ReviewRecord::opened_live(review, number, at)
        })
    }

    fn set_data(&mut self, id: &ReviewId, data: ReviewData) -> Result<ReviewRevision> {
        self.change_header(id, |record| {
            record.set_data(data);
            Ok(())
        })
    }

    fn set_covers(&mut self, id: &ReviewId, covers: Vec<TaskHandle>) -> Result<ReviewRevision> {
        self.change_header(id, |record| record.set_covers(covers))
    }

    fn set_baseline(&mut self, id: &ReviewId, baseline: CommitId) -> Result<ReviewRevision> {
        self.change_header(id, |record| record.set_baseline(baseline))
    }

    fn add_round(&mut self, id: &ReviewId, round: RoundContent) -> Result<RoundRevision> {
        let (_, review) = self.change(id, |record, at| record.add_round(round, at))?;
        RoundRevision::of_last(&review)
    }

    fn add_chain(
        &mut self,
        id: &ReviewId,
        chain: ChainId,
        place: ChainPlace,
        first: CommentContent,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, at| record.add_chain(chain, place, first, at))
    }

    fn reply(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        reply: CommentContent,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, at| record.reply(chain, reply, at))
    }

    fn edit_comment(&mut self, id: &ReviewId, content: CommentContent) -> Result<ChainRevision> {
        self.change_chain(id, |record, _| record.edit(content))
    }

    fn remove_comment(&mut self, id: &ReviewId, comment: &CommentId) -> Result<ReviewRevision> {
        self.change_header(id, |record| record.remove(comment))
    }

    fn resolve(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        by: Option<Actor>,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, at| record.resolve(chain, by, at))
    }

    fn set_anchor(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        anchor: Anchor,
    ) -> Result<ChainRevision> {
        self.change_chain(id, |record, _| record.set_anchor(chain, anchor))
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
