//! The review store (docs/code-review-design.md §3.10): what atm-lib reads and changes reviews through, whatever holds
//! them, with one method per thing a review does, so a store on another system can map each to its own calls. The
//! rules (who may, and when) are [`crate::rules`]', above every store; a store only keeps what it is given.

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Result, TaskHandle};

use crate::folder::UnreadableFolder;

use crate::model::{
    Actor, Anchor, Chain, Comment, CommentId, Patch, Review, ReviewHeader, ReviewId, ReviewRef,
    Round, Status,
};

pub use crate::model::{CommentFilter, NewReview, NewRound, ReviewFilter};

/// What holds a project's reviews: the folder under the task folder (ATM-563), or the memory, or (later) another
/// system. Every method keeps what it is given; [`crate::rules::Reviews`] decides whether it may be given.
#[cfg_attr(feature = "mock", mockall::automock)]
pub trait ReviewStore {
    /// The reviews' headers, newest first.
    ///
    /// # Errors
    /// When the reviews can't be read.
    fn list_reviews(&self, filter: &ReviewFilter) -> Result<Vec<ReviewHeader>>;

    /// The review a reference names (`CR-7`, `CR-8.1`, or its ID): a keyed lookup, whose cost doesn't grow with the
    /// number of reviews (ATM-1113); every write finds its review this way too.
    ///
    /// # Errors
    /// None by that reference (`NotFound`); a number two reviews have (`Invalid`, naming both, §3.10).
    fn get_review(&self, reference: &ReviewRef) -> Result<Review>;

    /// Keep a new review, with its first round; the store gives it its ID, number and reference.
    ///
    /// # Errors
    /// When it can't be written.
    fn create_review(&mut self, new: NewReview) -> Result<ReviewHeader>;

    /// Change its status.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_status(&mut self, id: &ReviewId, status: Status, by: &Actor) -> Result<()>;

    /// Change its title and summary.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn edit_summary(&mut self, id: &ReviewId, title: &str, summary: &str) -> Result<()>;

    /// Change the tasks it reviews.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_tasks(&mut self, id: &ReviewId, tasks: Vec<TaskHandle>) -> Result<()>;

    /// Name whose change it is (a review whose author wasn't known when it was opened).
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn set_author(&mut self, id: &ReviewId, author: &Actor) -> Result<()>;

    /// Add a round; its number.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn add_round(&mut self, id: &ReviewId, round: NewRound) -> Result<u32>;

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

    /// Start a chain with a top-level comment (open); the comment's ID.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn add_comment(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<CommentId>;

    /// Start a chain with a poke (ATM-611): on the review as a whole, never open; the poke's ID.
    ///
    /// # Errors
    /// No such review, or it can't be written.
    fn add_poke(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<CommentId>;

    /// Reply to a comment; the reply's ID.
    ///
    /// # Errors
    /// No such review or comment, or it can't be written.
    fn reply(&mut self, id: &ReviewId, to: &CommentId, body: &str, by: &Actor)
    -> Result<CommentId>;

    /// Change a comment's text.
    ///
    /// # Errors
    /// No such review or comment, or it can't be written.
    fn edit_comment(&mut self, id: &ReviewId, comment: &CommentId, body: &str) -> Result<()>;

    /// Set a top-level comment's resolved box.
    ///
    /// # Errors
    /// No such review or top-level comment, or it can't be written.
    fn resolve(&mut self, id: &ReviewId, top_level: &CommentId, resolved: bool) -> Result<()>;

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

    /// What it holds that atm can't read, a line each (for `atm doctor`); none for a store that only keeps what it
    /// was given.
    ///
    /// # Errors
    /// When the store can't be read.
    fn problems(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }

    /// The reviews it holds but can't read, by where they are (ATM-617: `atm review list` and the Reviews tab list
    /// them); none for a store that only keeps what it was given.
    ///
    /// # Errors
    /// When the store can't be read.
    fn unreadable(&self) -> Result<Vec<UnreadableFolder>> {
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

    /// What changes when any review does, without reading one (ATM-606, for a summary's cache and its `ETag`): two
    /// numbers that move with every change.
    fn stamp(&self) -> (u64, u128);

    /// The working copy whose files it keeps the reviews in (its git has their history); none for a store that keeps
    /// them elsewhere.
    fn working_copy(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// The file a review's header is kept in, from [`ReviewStore::working_copy`] (`/` between its parts, as git names
    /// files); none for a store that keeps them elsewhere.
    fn file_of(&self, header: &ReviewHeader) -> Option<String> {
        let _ = header;
        None
    }
}

mod shared;
