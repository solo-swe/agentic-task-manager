//! The review store (docs/code-review-design.md §3.10): what atm-lib reads and changes reviews through, whatever holds
//! them, with one method per thing a review does, so a store on another system can map each to its own calls. The
//! rules (who may, and when) are [`crate::rules`]', above every store; a store only keeps what it is given.

use atm_common::review::{BlameOrigin, ChainId};
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{ObjectId, Result, Revision, TaskHandle};
use atm_vcs::Vcs;

use crate::code_review::{ReviewModel, Rewrite};

use crate::model::{
    Actor, Anchor, Chain, Comment, CommentId, Patch, Review, ReviewHeader, ReviewId, ReviewRef,
    Round, Status, Takeover,
};

pub use crate::model::{
    CommentFilter, NewLiveReview, NewReview, NewRound, ReviewFilter, ReviewVersion,
};

/// A review its store holds but can't read (ATM-617): listed as such, never left out without a word.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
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

/// What a write to a review's header (its status, title and summary, tasks or author) left (ATM-1147): the header as
/// it is now, and the review's new version, so the caller shows it without reading the review again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderRevision {
    pub header: ReviewHeader,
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

impl HeaderRevision {
    /// `review`'s header and version, as a write left them.
    #[must_use]
    pub fn of(review: &Review) -> Self {
        Self {
            header: review.header.clone(),
            version: review.version(),
        }
    }
}

impl RoundRevision {
    /// `review`'s last round and version, as adding the round left them.
    ///
    /// # Errors
    /// The review has no round (a store that kept none).
    pub fn of_last(review: &Review) -> Result<Self> {
        let round = review
            .rounds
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
    /// `review` holds no such comment.
    pub fn of(review: &Review, comment: CommentId) -> Result<Self> {
        let chain = review.chain_of(&comment).cloned().ok_or_else(|| {
            atm_common::Error::NotFound(format!(
                "{}: no comment {comment}",
                review.header.reference
            ))
        })?;
        Ok(Self {
            comment,
            chain,
            version: review.version(),
        })
    }
}

/// A review as a listing finds it: its header, and the branch whose copy of the reviews holds it, for a store that
/// keeps them on branches (the folder store: a review opened in another worktree is on that worktree's branch until it
/// is merged); none for one that keeps every review in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewEntry {
    pub header: ReviewHeader,
    pub branch: Option<atm_common::BranchName>,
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
    /// The reviews' headers, newest first.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn list_reviews(&self, filter: &ReviewFilter) -> Result<Vec<ReviewHeader>>;

    /// Every review `filter` keeps, wherever the store holds it, each with its branch ([`ReviewEntry`]): the reviews
    /// lists and searches show. [`ReviewStore::list_reviews`] gives those the project's own branch holds; a store
    /// that keeps every review in one place lists the same, on no branch.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn listed(&self, filter: &ReviewFilter) -> Result<Vec<ReviewEntry>> {
        Ok(self
            .list_reviews(filter)?
            .into_iter()
            .map(|header| ReviewEntry {
                header,
                branch: None,
            })
            .collect())
    }

    /// The review a reference names (`CR-7`, `CR-8.1`, or its ID): a keyed lookup, whose cost doesn't grow with the
    /// number of reviews (ATM-1113); every write finds its review this way too.
    ///
    /// # Errors
    /// None by that reference (`NotFound`); a number two reviews have (`Invalid`, naming both, §3.10).
    fn get_review(&self, reference: &ReviewRef) -> Result<Review>;

    /// The review a reference names, in ADR-018's model (CR-520 c21), under the reference the store gives it now: found
    /// as [`ReviewStore::get_review`] finds it.
    ///
    /// # Errors
    /// As [`ReviewStore::get_review`]'s.
    fn review(&self, reference: &ReviewRef) -> Result<ReviewModel>;

    /// Keep a new review, with its first round; the store gives it its ID, number and reference.
    ///
    /// # Errors
    /// When it can't be written.
    fn create_review(&mut self, new: NewReview) -> Result<ReviewHeader>;

    /// Keep a new live review (ATM-1123): its header, live, with the baseline and no round; the store gives it its ID,
    /// number and reference.
    ///
    /// # Errors
    /// When it can't be written.
    fn create_live_review(&mut self, new: NewLiveReview) -> Result<ReviewHeader>;

    /// Change its status; the header and version it left.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_status(&mut self, id: &ReviewId, status: Status, by: &Actor) -> Result<HeaderRevision>;

    /// Change its title and summary; the header and version it left.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn edit_summary(&mut self, id: &ReviewId, title: &str, summary: &str)
    -> Result<HeaderRevision>;

    /// Change the tasks it reviews; the header and version it left.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_tasks(&mut self, id: &ReviewId, tasks: Vec<TaskHandle>) -> Result<HeaderRevision>;

    /// Name whose change it is (a review whose author wasn't known when it was opened); the header and version it
    /// left.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_author(&mut self, id: &ReviewId, author: &Actor) -> Result<HeaderRevision>;

    /// Record a take (ATM-1155, ATM-1156): its taker answers the review from now; the header and version it left.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn take_over(&mut self, id: &ReviewId, takeover: &Takeover) -> Result<HeaderRevision>;

    /// Compare a live review's working copy with another commit (ATM-1123); the header and version it left.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_baseline(&mut self, id: &ReviewId, baseline: &ObjectId) -> Result<HeaderRevision>;

    /// Add a round; the round as kept (its number) and the review's version.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn add_round(&mut self, id: &ReviewId, round: NewRound) -> Result<RoundRevision>;

    /// A round's diff.
    ///
    /// # Errors
    /// No such review or round.
    fn round_diff(&self, id: &ReviewId, round: u32) -> Result<Patch>;

    /// Its chains.
    ///
    /// # Errors
    /// No such review.
    fn list_comments(&self, id: &ReviewId, filter: &CommentFilter) -> Result<Vec<Chain>>;

    /// One comment, a reply or a top-level one.
    ///
    /// # Errors
    /// No such review or comment.
    fn get_comment(&self, id: &ReviewId, comment: &CommentId) -> Result<Comment>;

    /// Start a chain with a top-level comment (open); the comment, its chain and the review's version.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn add_comment(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision>;

    /// Start a chain with a poke (ATM-611): on the review as a whole, never open; the poke, its chain and the
    /// review's version.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn add_poke(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision>;

    /// Reply to a comment; the reply, its chain and the review's version.
    ///
    /// # Errors
    /// No such review or comment, or it can't be written.
    fn reply(
        &mut self,
        id: &ReviewId,
        to: &CommentId,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision>;

    /// Change a comment's text; the comment, its chain and the review's version.
    ///
    /// # Errors
    /// No such review or comment, or it can't be written.
    fn edit_comment(
        &mut self,
        id: &ReviewId,
        comment: &CommentId,
        body: &str,
    ) -> Result<ChainRevision>;

    /// Resolve the chain a top-level comment begins, by `by`, or open it again; the comment, its chain and the review's
    /// version.
    ///
    /// # Errors
    /// No such review or top-level comment, or it can't be written.
    fn resolve(
        &mut self,
        id: &ReviewId,
        top_level: &CommentId,
        resolved: bool,
        by: &Actor,
    ) -> Result<ChainRevision>;

    /// Anchor chain `chain` to `origin`, its first line's blame origin (ATM-1130: a live comment whose line a commit
    /// took in), so it is followed from it in every later round.
    ///
    /// # Errors
    /// No such review or chain, or it can't be written.
    fn set_origin(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        origin: BlameOrigin,
    ) -> Result<ChainRevision>;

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

    /// Every review it can read, whole, with its comments (ATM-606: what waits on the user, in one read). A store
    /// that reads them in one go says so; the default reads each.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn reviews(&self) -> Result<Vec<Review>> {
        self.list_reviews(&ReviewFilter::default())?
            .iter()
            .map(|h| self.get_review(&ReviewRef(h.id.0.clone())))
            .collect()
    }

    /// The reviews waiting on `me`, and why, the longest waiting first ([`crate::waiting`]): every project's summary
    /// asks it on each refresh. The default reads every review; a store with an index answers from it.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn waiting_on(&self, me: &Actor) -> Result<Vec<crate::waiting::WaitingReview>> {
        Ok(crate::waiting::waiting_on(self.reviews()?, me))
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

    /// The first round of the review `header` is of; none when it has no readable one (ATM-630: the commit it was
    /// made at says which task its keys meant then).
    fn first_round(&self, header: &ReviewHeader) -> Option<Round> {
        self.get_review(&ReviewRef(header.id.0.clone()))
            .ok()?
            .rounds
            .into_iter()
            .find(|r| r.number == 1)
    }

    /// What the reviews are at, without reading one (ATM-606, for a summary's cache and its `ETag`): it changes when
    /// any review does.
    fn revision(&self) -> Revision;

    /// The commit that added the review `header` is of, in the project's history: what tells which task its keys meant
    /// then (ATM-630). None for a store that keeps its reviews outside version control, or a review never committed.
    fn added_in(&self, header: &ReviewHeader) -> Option<ObjectId> {
        let _ = header;
        None
    }

    /// `review` as the commit `tip` of the project's history `vcs` holds it, when it changed there since `base`
    /// (ATM-1159: a watch reads a shared branch's fetched tip, nothing merged); its rounds are `review`'s. None when it
    /// is the same, when `tip` doesn't hold it, or for a store that keeps its reviews outside the project's history.
    fn as_committed(
        &self,
        vcs: &Vcs,
        review: &Review,
        base: &ObjectId,
        tip: &ObjectId,
    ) -> Option<Review> {
        let _ = (vcs, review, base, tip);
        None
    }

    /// Bring every review an older atm kept into this atm's format (`atm db migrate`, CR-520 c15), who did what read
    /// from the history `vcs` holds: what was done with each, those in this format already left out. A store that
    /// holds nothing an older atm wrote converts nothing.
    ///
    /// # Errors
    /// When the reviews can't be listed; a review that can't be converted is [`ReviewConversion::Refused`].
    fn convert_older(&mut self, vcs: &Vcs) -> Result<Vec<ReviewConversion>>;
}

/// What converting one review an older atm wrote did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewConversion {
    /// Written in this atm's format: where the store keeps it (a folder's name).
    Converted(String),
    /// Left as it was, and why.
    Refused { review: String, reason: String },
}

mod repository;
pub use repository::RepositoryReviews;
mod shared;
