use atm_common::review::ChainId;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{ObjectId, Result, Revision, TaskHandle};
use atm_vcs::Vcs;

use crate::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, CommentContent, CommitId, LiveReview, ReviewData,
    ReviewIdentity, ReviewModel, Rewrite, Round, RoundContent,
};

use crate::model::{Actor, CommentId, ReviewId, ReviewRef};

pub use crate::model::{CommentFilter, ReviewFilter, ReviewVersion};

/// A review its store holds but can't read (ATM-617): listed as such, never left out without a word.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct UnreadableReview {
    /// What tells it apart from the others its store can't read, in the store's own words. Served as `folder`, the
    /// name the dashboard and older readers know.
    #[serde(rename = "folder")]
    pub name: String,
    /// The review it is, as far as its store can tell (`CR-13`).
    pub reference: String,
    /// Why it can't be read.
    pub problem: String,
}

/// The statuses of the reviews asked for that a store holds, and the references (`CR-13`) of those among them it holds
/// but can't read: what a page of tasks shows of the reviews its tasks name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewStatusReport {
    pub statuses: std::collections::BTreeMap<ReviewId, atm_common::review::Status>,
    pub unreadable: Vec<String>,
}

/// A review at a glance, read without its comments (ATM-1366): what a timeline draws of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewOutline {
    pub reference: ReviewRef,
    pub title: String,
    pub status: atm_common::review::Status,
    pub created: atm_common::Instant,
    pub updated: atm_common::Instant,
    /// When each of its rounds came, in order.
    pub rounds: Vec<atm_common::Instant>,
}

impl ReviewOutline {
    /// The header of a review read whole.
    #[must_use]
    pub fn of(review: &ReviewModel) -> Self {
        Self {
            reference: review.identity().reference.clone(),
            title: review.data().title.as_str().to_owned(),
            status: review.data().status,
            created: review.data().created,
            updated: review.data().updated,
            rounds: review.rounds().iter().map(|round| round.at).collect(),
        }
    }
}

/// What a write to what a review says about itself (its data, the tasks it covers, its baseline) or a comment removed
/// left (ATM-1147): its data as it is now, and the review's new version, so the caller shows it without reading the
/// review again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRevision {
    pub data: ReviewData,
    pub version: ReviewVersion,
}

/// What a round added left (ATM-1147): the round as kept, and the review's new version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundRevision {
    pub round: Round,
    pub version: ReviewVersion,
}

/// What a write to a comment (a new chain, a poke, a reply, an edit or a resolve) left (ATM-1147): the comment it
/// wrote, the chain holding it as it is now, and the review's new version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainRevision {
    pub comment: CommentId,
    pub chain: Chain,
    pub version: ReviewVersion,
}

impl ReviewRevision {
    /// `review`'s data and version, as a write left them.
    #[must_use]
    pub fn of(review: &ReviewModel) -> Self {
        Self {
            data: review.data().clone(),
            version: review.version(),
        }
    }
}

impl RoundRevision {
    /// `review`'s last round and version, as adding the round left them.
    ///
    /// # Errors
    /// The review has no round (a store that kept none).
    pub fn of_last(review: &ReviewModel) -> Result<Self> {
        let round = review
            .rounds()
            .last()
            .cloned()
            .ok_or_else(|| atm_common::Error::failed("the round wasn't kept"))?;
        Ok(Self {
            round,
            version: review.version(),
        })
    }
}

impl ChainRevision {
    /// The chain holding `comment` in `review`, and its version, as the write left them.
    ///
    /// # Errors
    /// No chain holds it (a store that didn't keep it).
    pub fn of(review: &ReviewModel, comment: CommentId) -> Result<Self> {
        let chain = review
            .chain_of(&comment)
            .cloned()
            .ok_or_else(|| atm_common::Error::failed(format!("comment {comment} wasn't kept")))?;
        Ok(Self {
            chain,
            comment,
            version: review.version(),
        })
    }
}

/// A review as a listing finds it: the review, and the branch whose copy of the reviews holds it, for a store that
/// keeps them on branches (the folder store: a review opened in another worktree is on that worktree's branch until it
/// is merged); none for one that keeps every review in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewEntry {
    pub review: ReviewModel,
    pub branch: Option<atm_common::BranchName>,
}

pub(crate) fn newest_first(
    filter: &ReviewFilter,
    reviews: impl IntoIterator<Item = ReviewModel>,
) -> Vec<ReviewModel> {
    let mut listed: Vec<ReviewModel> = reviews
        .into_iter()
        .filter(|r| filter.statuses.is_empty() || filter.statuses.contains(&r.data().status))
        .filter(|r| filter.task.as_ref().is_none_or(|t| r.covers().contains(t)))
        .filter(|r| {
            filter
                .changed_since
                .is_none_or(|since| r.data().updated >= since)
        })
        .collect();
    listed.sort_by(|a, b| {
        (&b.data().created, &b.identity().id).cmp(&(&a.data().created, &a.identity().id))
    });
    listed
}

pub(crate) fn number_references(reviews: &mut [&mut ReviewModel]) {
    name_by_number(
        reviews,
        |r| {
            (
                r.identity().number,
                r.data().created,
                r.identity().id.clone(),
            )
        },
        |r, reference| r.refer_to_as(reference),
    );
}

pub(crate) fn name_by_number<T>(
    reviews: &mut [T],
    key: impl Fn(&T) -> (u32, atm_common::Instant, ReviewId),
    mut name: impl FnMut(&mut T, ReviewRef),
) {
    reviews.sort_by_key(|r| key(r));
    let mut at = 0;
    while at < reviews.len() {
        let number = key(&reviews[at]).0;
        let same = reviews[at..]
            .iter()
            .take_while(|r| key(r).0 == number)
            .count();
        for (i, review) in reviews[at..at + same].iter_mut().enumerate() {
            name(
                review,
                if same == 1 {
                    ReviewRef::numbered(number)
                } else {
                    ReviewRef(format!("CR-{number}.{}", i + 1))
                },
            );
        }
        at += same;
    }
}

pub(crate) fn find_review<'a>(
    reference: &ReviewRef,
    reviews: impl IntoIterator<Item = &'a ReviewModel>,
    unreadable: &[UnreadableReview],
) -> Result<&'a ReviewModel> {
    let reviews: Vec<&ReviewModel> = reviews.into_iter().collect();
    if let Some(found) = reviews.iter().find(|r| {
        let identity = r.identity();
        identity.reference == *reference || identity.id.0 == reference.0
    }) {
        return Ok(found);
    }
    let prefix = format!("{}.", reference.0);
    let clashing: Vec<&&ReviewModel> = reviews
        .iter()
        .filter(|r| r.identity().reference.0.starts_with(&prefix))
        .collect();
    if clashing.is_empty() {
        if let Some(bad) = unreadable.iter().find(|u| u.reference == reference.0) {
            return Err(atm_common::Error::failed(format!(
                "{reference} can't be read: {}",
                bad.problem
            )));
        }
        return Err(atm_common::Error::NotFound(format!(
            "no review {reference}"
        )));
    }
    let names: Vec<String> = clashing
        .iter()
        .map(|r| format!("{} ({})", r.identity().reference, r.data().title.as_str()))
        .collect();
    Err(atm_common::Error::Invalid(format!(
        "{reference} is {} reviews: {} (two clones took the number; name one)",
        clashing.len(),
        names.join(", ")
    )))
}

/// What recording a rewrite did: recorded it, or found one of its name already there, which stands (ADR-018 §4.6:
/// recorded once; the hook's, the first, is kept over a comparison's after it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RewriteRecording {
    Recorded,
    AlreadyRecorded,
}

/// What holds a project's reviews: the folder under the task folder (ATM-563), or the memory, or (later) another
/// system. Every method keeps what it is given; [`crate::rules::Reviews`] decides whether it may be given.
#[cfg_attr(feature = "mock", mockall::automock)]
pub trait ReviewStore {
    /// The reviews `filter` keeps, whole, with their comments, in the model, newest first (ATM-606: what waits on the
    /// user, in one read).
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn list(&self, filter: &ReviewFilter) -> Result<Vec<ReviewModel>>;

    /// The outlines of the reviews [`ReviewStore::list`] gives for `filter`, in its order, without their comments. The
    /// default reads them whole; a store that keeps comments apart reads only the reviews and their rounds.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn outlines(&self, filter: &ReviewFilter) -> Result<Vec<ReviewOutline>> {
        Ok(self.list(filter)?.iter().map(ReviewOutline::of).collect())
    }

    /// Every review `filter` keeps, wherever the store holds it, each with its branch ([`ReviewEntry`]): the reviews
    /// lists and searches show. [`ReviewStore::list`] gives those the project's own branch holds; a store that keeps
    /// every review in one place lists the same, on no branch.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn listed(&self, filter: &ReviewFilter) -> Result<Vec<ReviewEntry>> {
        Ok(self
            .list(filter)?
            .into_iter()
            .map(|review| ReviewEntry {
                review,
                branch: None,
            })
            .collect())
    }

    /// The branch the review `id` is on, as [`ReviewStore::listed`] gives it: none in a store that keeps every review
    /// in one place, which answers without reading any.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn branch_of(&self, id: &ReviewId) -> Result<Option<atm_common::BranchName>> {
        let _ = id;
        Ok(None)
    }

    /// The statuses of the reviews `ids` name, and which of them it holds but can't read. The default reads every
    /// review; a store with an index reads only those.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn statuses(&self, ids: &[ReviewId]) -> Result<ReviewStatusReport> {
        let statuses = self
            .list(&ReviewFilter::default())?
            .into_iter()
            .filter(|review| ids.contains(&review.identity().id))
            .map(|review| (review.identity().id.clone(), review.data().status))
            .collect();
        let unreadable = self
            .unreadable()?
            .into_iter()
            .map(|review| review.reference)
            .collect();
        Ok(ReviewStatusReport {
            statuses,
            unreadable,
        })
    }

    /// The review a reference names (`CR-7`, `CR-8.1`, or its ID), in ADR-018's model (CR-520 c21), under the
    /// reference the store gives it now: a keyed lookup, whose cost doesn't grow with the number of reviews
    /// (ATM-1113); every write finds its review this way too.
    ///
    /// # Errors
    /// None by that reference (`NotFound`); a number two reviews have (`Invalid`, naming both, §3.10).
    fn review(&self, reference: &ReviewRef) -> Result<ReviewModel>;

    /// Keep a new code review, as given, with `first` its first round (CR-520 c29): the store gives it its ID, number
    /// and reference (the identity given is replaced), and stamps its creation, its update and its first round with
    /// its clock's time (c31: the times given are replaced too). The review as kept.
    ///
    /// # Errors
    /// `Refused` for a review given with rounds or chains already, or a first round that isn't round 1; when it can't
    /// be written.
    fn create_code(&mut self, review: CodeReview, first: RoundContent) -> Result<ReviewModel>;

    /// Keep a new live review (ATM-1123), as given, with no chain: its ID, number, reference and times the store's, as
    /// [`Self::create_code`] gives them. The review as kept.
    ///
    /// # Errors
    /// `Refused` for a review given with chains already; when it can't be written.
    fn create_live(&mut self, review: LiveReview) -> Result<ReviewModel>;

    /// What the review says about itself from now: its title, summary, status, author, worker and reviewers as given,
    /// its creation as it was, its update stamped. The data and version it left.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_data(&mut self, id: &ReviewId, data: ReviewData) -> Result<ReviewRevision>;

    /// The tasks it decides from now; the data and version it left.
    ///
    /// # Errors
    /// No such review, a live review given tasks (it decides none: `Refused`), or it can't be written.
    fn set_covers(&mut self, id: &ReviewId, covers: Vec<TaskHandle>) -> Result<ReviewRevision>;

    /// Compare a live review's working copy with another commit (ATM-1123); the data and version it left.
    ///
    /// # Errors
    /// No such review, one that isn't live (`Refused`), or it can't be written.
    fn set_baseline(&mut self, id: &ReviewId, baseline: CommitId) -> Result<ReviewRevision>;

    /// Add a round, stamped with the store's time; the round as kept and the review's version. A round whose number
    /// another writer took meanwhile is kept as the next (CR-520 c25), and the revision names the number it has.
    ///
    /// # Errors
    /// No such review, a live review (it has no rounds: `Refused`), or it can't be written.
    fn add_round(&mut self, id: &ReviewId, round: RoundContent) -> Result<RoundRevision>;

    /// Start chain `chain` at `place` with `first`, stamped with the store's time; the comment, its chain and the
    /// review's version. A chain or comment ID another writer took meanwhile is kept as the next free one, and the
    /// revision names the ones it has.
    ///
    /// # Errors
    /// No such review, a place in a round it hasn't (`Refused`), or it can't be written.
    fn add_chain(
        &mut self,
        id: &ReviewId,
        chain: ChainId,
        place: ChainPlace,
        first: CommentContent,
    ) -> Result<ChainRevision>;

    /// Reply in chain `chain`, stamped with the store's time; the reply (under the next free ID if its was taken
    /// meanwhile), its chain and the review's version.
    ///
    /// # Errors
    /// No such review or chain, or it can't be written.
    fn reply(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        reply: CommentContent,
    ) -> Result<ChainRevision>;

    /// Replace the comment `content` names (by its ID) with `content`: its text or state changed; the comment, its
    /// chain and the review's version.
    ///
    /// # Errors
    /// No such review or comment, or it can't be written.
    fn edit_comment(&mut self, id: &ReviewId, content: CommentContent) -> Result<ChainRevision>;

    /// Remove a comment: a reply, or a chain's first comment with its chain; the data and version it left.
    ///
    /// # Errors
    /// No such review or comment, or it can't be written.
    fn remove_comment(&mut self, id: &ReviewId, comment: &CommentId) -> Result<ReviewRevision>;

    /// Resolve chain `chain` by `by`, at the store's time, or open it again with none; its first comment, the chain
    /// and the review's version.
    ///
    /// # Errors
    /// No such review or chain, or it can't be written.
    fn resolve(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        by: Option<Actor>,
    ) -> Result<ChainRevision>;

    /// Anchor chain `chain` at `anchor` from now (ATM-1130: a live comment whose line a commit took in, anchored to its
    /// blame origin); its first comment, the chain and the review's version.
    ///
    /// # Errors
    /// No such review or chain, or it can't be written.
    fn set_anchor(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        anchor: Anchor,
    ) -> Result<ChainRevision>;

    /// Keep `review` whole, as given: its ID, number, times, rounds, chains and comments, drafts too, as another store
    /// held them (`atm db convert`, ATM-1086). One the store holds by that ID already is replaced by it. Numbers given
    /// from now are past the highest kept. The review as kept.
    ///
    /// # Errors
    /// It can't be written.
    fn import(&mut self, review: ReviewModel) -> Result<ReviewModel>;

    /// Keep each of `reviews` as [`ReviewStore::import`] keeps one, without reading back what it wrote. How many were
    /// kept.
    ///
    /// # Errors
    /// It can't be written; what was written before stays.
    fn import_all(&mut self, reviews: Vec<ReviewModel>) -> Result<usize> {
        let count = reviews.len();
        for review in reviews {
            self.import(review)?;
        }
        Ok(count)
    }

    /// Sync with the store's other replicas as `urgency` says; what it did, in the store's words.
    ///
    /// # Errors
    /// The sync failed (offline, the remote refused).
    fn sync(
        &self,
        urgency: atm_common::sync_status::SyncUrgency,
    ) -> Result<atm_common::sync_status::SyncOutcome> {
        use atm_common::sync_status::SyncUrgency::{Now, WhenDue};
        match urgency {
            Now | WhenDue => Ok(atm_common::sync_status::SyncOutcome::NothingToSync(
                "this review store keeps nothing to sync",
            )),
        }
    }

    /// What keeps it synced with its other replicas while its project is watched, as the project's tasks are kept,
    /// until it is dropped: none for a store with nothing to sync, or no reviews yet.
    ///
    /// # Errors
    /// The store can't be read.
    fn keep_synced(&self) -> Result<Option<Subscription>> {
        Ok(None)
    }

    /// Its writes from now on are by `author`, for a store that records who wrote each change in its history. A store
    /// that doesn't keeps who did what in the reviews alone, and ignores it.
    fn write_as(&mut self, author: &Actor) {
        let _ = author;
    }

    /// The paths, from the project's root, of the files and folders this store keeps reviews in, in the working tree.
    fn data_files(&self) -> Vec<String> {
        Vec::new()
    }

    /// What is wrong with the configuration keys this store reads, in `atm doctor`'s words.
    fn config_problems(&self) -> Vec<String> {
        Vec::new()
    }

    /// What the store's own check of the reviews it keeps finds, reading only, in `atm doctor`'s words: nothing for a
    /// store with no check of its own, or none to check yet.
    fn health(&self) -> atm_common::StoreFindings {
        atm_common::StoreFindings::default()
    }

    /// Why the store can't tell which reviews the project has, when it can't (its reviews aren't in this clone, and
    /// they couldn't be fetched): its reads then answer as a project with none, so a command that only looks at
    /// reviews on the way goes on, and one that is about reviews says this instead.
    fn unreached(&self) -> Option<String> {
        None
    }

    /// Record a history rewrite beside the reviews (ADR-018 §4.6, §7), by its name: one of that name already there is
    /// kept as it is.
    ///
    /// # Errors
    /// It can't be written.
    fn record_rewrite(&mut self, rewrite: &Rewrite) -> Result<RewriteRecording>;

    /// The history rewrites recorded, by name; one that can't be read (malformed, a symlink) is left out.
    ///
    /// # Errors
    /// They can't be listed.
    fn rewrites(&self) -> Result<Vec<Rewrite>>;

    /// Be told when any review changes, until the [`Subscription`] is dropped (push or poll: the store's business).
    ///
    /// # Errors
    /// When the store can't be watched.
    fn subscribe(&self, on_change: OnChange) -> Result<Subscription>;

    /// The reviews waiting on `me`, and why, the longest waiting first ([`crate::waiting`]): every project's summary
    /// asks it on each refresh. The default reads every review; a store with an index answers from it.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn waiting_on(&self, me: &Actor) -> Result<Vec<crate::waiting::WaitingReview>> {
        Ok(crate::waiting::waiting_on(
            self.list(&ReviewFilter::default())?,
            me,
        ))
    }

    /// What it holds that atm can't read, a line each (for `atm doctor`); none for a store that only keeps what it
    /// was given.
    ///
    /// # Errors
    /// When the store can't be read.
    fn problems(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    /// The reviews it holds but can't read, by name (ATM-617: `atm review list` and the Reviews tab list them); none
    /// for a store that only keeps what it was given.
    ///
    /// # Errors
    /// When the store can't be read.
    fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
        Ok(Vec::new())
    }

    /// What the reviews are at, without reading one (ATM-606, for a summary's cache and its `ETag`): it changes when
    /// any review does.
    fn revision(&self) -> Revision;

    /// The commit that added the review `review` names, in the project's history: what tells which task its keys
    /// meant then (ATM-630). None for a store that keeps its reviews outside version control, or a review never
    /// committed.
    fn added_in(&self, review: &ReviewIdentity) -> Option<ObjectId> {
        let _ = review;
        None
    }

    /// `review` as the commit `tip` of the project's history `vcs` holds it, when it changed there since `base`
    /// (ATM-1159: a watch reads a shared branch's fetched tip, nothing merged); its rounds are `review`'s. None when it
    /// is the same, when `tip` doesn't hold it, or for a store that keeps its reviews outside the project's history.
    fn as_committed(
        &self,
        vcs: &Vcs,
        review: &ReviewModel,
        base: &ObjectId,
        tip: &ObjectId,
    ) -> Option<ReviewModel> {
        let _ = (vcs, review, base, tip);
        None
    }

    /// `review` as the commit `at` of the project's history `vcs` holds it, its rounds as that commit has them: the
    /// common ancestor two copies of a review are merged from. None when `at` doesn't hold it, or for a store that
    /// keeps its reviews outside the project's history.
    fn at_commit(&self, vcs: &Vcs, review: &ReviewModel, at: &ObjectId) -> Option<ReviewModel> {
        let _ = (vcs, review, at);
        None
    }

    /// Bring every review an older atm kept into this atm's format (`atm db migrate`, CR-520 c15), who did what read
    /// from the history `vcs` holds: what was done with each, those in this format already left out. A store that
    /// holds nothing an older atm wrote converts nothing.
    ///
    /// # Errors
    /// When the reviews can't be listed; a review that can't be converted is [`ReviewConversion::Refused`].
    fn convert_older(&mut self, vcs: &Vcs) -> Result<Vec<ReviewConversion>>;

    /// Where the reviews it holds are the same: in this working copy alone (committed with the code, a branch's own),
    /// or in every copy of the project, so one a task names that it hasn't is one not synced here yet.
    fn reach(&self) -> ReviewReach {
        ReviewReach::WorkingCopy
    }
}

/// Where a review store's reviews are the same ([`ReviewStore::reach`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewReach {
    /// This working copy's: another branch may have reviews this one hasn't.
    WorkingCopy,
    /// Every copy's, kept apart until synced (a sidedb database).
    EveryCopy,
}

/// What converting one review an older atm wrote did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewConversion {
    /// Written in this atm's format: where the store keeps it (a folder's name).
    Converted(String),
    /// Left as it was, and why.
    Refused { review: String, reason: String },
}

mod shared;
