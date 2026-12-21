//! A review store in memory, for tests: everything a store keeps, nothing kept past it. Numbers go up from 1, and a
//! write tells its subscriptions (as atm-db's memory store does).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Clock, Error, FixedClock, Instant, ObjectId, Result, TaskHandle};

use crate::code_review::Rewrite;
use crate::model::{
    Actor, Anchor, Chain, Comment, CommentId, Patch, Review, ReviewHeader, ReviewId, ReviewRef,
    Round, Status, Takeover,
};
use crate::store::{
    ChainRevision, CommentFilter, HeaderRevision, NewLiveReview, NewReview, NewRound, ReviewFilter,
    ReviewStore, RewriteRecording, RoundRevision,
};

type Listeners = Arc<Mutex<Vec<(u64, OnChange)>>>;

/// Reviews in memory, stamped by its clock's time: a fixed one unless given another ([`MemoryStore::with_clock`]: the
/// test runtime's), never the system's (ATM-987).
pub struct MemoryStore {
    reviews: Vec<Review>,
    patches: HashMap<(ReviewId, u32), Patch>,
    /// The history rewrites recorded, by name
    rewrites: Vec<Rewrite>,
    listeners: Listeners,
    next_listener: AtomicU64,
    clock: Arc<dyn Clock>,
    /// How many writes it has kept: its stamp moves with each
    changes: u64,
}

impl Default for MemoryStore {
    fn default() -> Self {
        Self {
            reviews: Vec::new(),
            patches: HashMap::new(),
            rewrites: Vec::new(),
            listeners: Listeners::default(),
            next_listener: AtomicU64::new(0),
            clock: Arc::new(FixedClock::at(Instant::EPOCH)),
            changes: 0,
        }
    }
}

/// Removes its listener when the subscription is dropped.
struct ListenerGuard(Listeners, u64);

impl Drop for ListenerGuard {
    fn drop(&mut self) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|(id, _)| *id != self.1);
    }
}

/// Tell `listeners` of a change.
pub(crate) fn tell(listeners: &Listeners) {
    let listeners = listeners.lock().map(|l| l.clone()).unwrap_or_default();
    for (_, on_change) in listeners {
        on_change();
    }
}

impl MemoryStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same store, its reviews stamped by `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    fn by_id(&self, id: &ReviewId) -> Result<&Review> {
        self.reviews
            .iter()
            .find(|r| &r.header.id == id)
            .ok_or_else(|| Error::NotFound(format!("no review {}", id.0)))
    }

    /// Apply `edit` to a review, mark it updated and tell the subscriptions. What `edit` gave, and the review as kept.
    fn edit<T>(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut Review) -> Result<T>,
    ) -> Result<(T, Review)> {
        let stamp = self.clock.now();
        let review = self
            .reviews
            .iter_mut()
            .find(|r| &r.header.id == id)
            .ok_or_else(|| Error::NotFound(format!("no review {}", id.0)))?;
        let out = edit(review)?;
        review.header.updated = stamp;
        let kept = review.clone();
        self.changes += 1;
        tell(&self.listeners);
        Ok((out, kept))
    }

    /// A change to a review's header, as [`Self::edit`] makes it; the header and version it left.
    fn edit_header(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut Review),
    ) -> Result<HeaderRevision> {
        let ((), review) = self.edit(id, |review| {
            edit(review);
            Ok(())
        })?;
        Ok(HeaderRevision::of(&review))
    }

    /// A change to a comment, as [`Self::edit`] makes it, `edit` giving the comment it wrote; that comment's chain and
    /// the version it left.
    fn edit_chain(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut Review) -> Result<CommentId>,
    ) -> Result<ChainRevision> {
        let (comment, review) = self.edit(id, edit)?;
        ChainRevision::of(&review, comment)
    }
}

impl ReviewStore for MemoryStore {
    fn list_reviews(&self, filter: &ReviewFilter) -> Result<Vec<ReviewHeader>> {
        let mut headers: Vec<ReviewHeader> = self
            .reviews
            .iter()
            .map(|r| r.header.clone())
            .filter(|h| filter.statuses.is_empty() || filter.statuses.contains(&h.status))
            .filter(|h| filter.task.as_ref().is_none_or(|t| h.tasks.contains(t)))
            .collect();
        headers.reverse();
        Ok(headers)
    }

    fn get_review(&self, reference: &ReviewRef) -> Result<Review> {
        self.reviews
            .iter()
            .find(|r| r.header.reference == *reference || r.header.id.0 == reference.0)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("no review {reference}")))
    }

    fn create_review(&mut self, new: NewReview) -> Result<ReviewHeader> {
        let number = self
            .reviews
            .iter()
            .map(|r| r.header.number)
            .max()
            .unwrap_or(0)
            + 1;
        let now = self.clock.now();
        let header = ReviewHeader {
            id: ReviewId::new(),
            reference: ReviewRef::numbered(number),
            number,
            title: new.title,
            status: new.status,
            tasks: new.tasks,
            author: new.author,
            worker: None,
            reviewers: new.reviewers,
            baseline: new.baseline,
            created: now,
            updated: now,
        };
        self.patches.insert((header.id.clone(), 1), new.first.patch);
        self.reviews.push(Review {
            header: header.clone(),
            summary: new.summary,
            chains: Vec::new(),
            rounds: vec![Round {
                number: 1,
                kind: new.first.kind,
                submodule: new.first.submodule,
                files: new.first.files,
                by: new.first.by,
                at: now,
                note: new.first.note,
            }],
        });
        self.changes += 1;
        tell(&self.listeners);
        Ok(header)
    }

    fn create_live_review(&mut self, new: NewLiveReview) -> Result<ReviewHeader> {
        let number = self
            .reviews
            .iter()
            .map(|r| r.header.number)
            .max()
            .unwrap_or(0)
            + 1;
        let now = self.clock.now();
        let header = ReviewHeader {
            id: ReviewId::new(),
            reference: ReviewRef::numbered(number),
            number,
            title: new.title,
            status: Status::Live,
            tasks: Vec::new(),
            author: new.author,
            worker: None,
            reviewers: new.reviewers,
            baseline: Some(new.baseline),
            created: now,
            updated: now,
        };
        self.reviews.push(Review {
            header: header.clone(),
            summary: String::new(),
            chains: Vec::new(),
            rounds: Vec::new(),
        });
        self.changes += 1;
        tell(&self.listeners);
        Ok(header)
    }

    fn set_status(&mut self, id: &ReviewId, status: Status, _by: &Actor) -> Result<HeaderRevision> {
        self.edit_header(id, |review| review.header.status = status)
    }

    fn edit_summary(
        &mut self,
        id: &ReviewId,
        title: &str,
        summary: &str,
    ) -> Result<HeaderRevision> {
        self.edit_header(id, |review| {
            title.clone_into(&mut review.header.title);
            summary.clone_into(&mut review.summary);
        })
    }

    fn set_tasks(&mut self, id: &ReviewId, tasks: Vec<TaskHandle>) -> Result<HeaderRevision> {
        self.edit_header(id, |review| review.header.tasks = tasks)
    }

    fn set_author(&mut self, id: &ReviewId, author: &Actor) -> Result<HeaderRevision> {
        self.edit_header(id, |review| review.header.author = Some(author.clone()))
    }

    fn take_over(&mut self, id: &ReviewId, takeover: &Takeover) -> Result<HeaderRevision> {
        self.edit_header(id, |review| review.header.worker = Some(takeover.clone()))
    }

    fn set_baseline(&mut self, id: &ReviewId, baseline: &ObjectId) -> Result<HeaderRevision> {
        self.edit_header(id, |review| review.header.baseline = Some(baseline.clone()))
    }

    fn add_round(&mut self, id: &ReviewId, round: NewRound) -> Result<RoundRevision> {
        let stamp = self.clock.now();
        let (number, review) = self.edit(id, |review| Ok(review.push_round(&round, stamp)))?;
        self.patches.insert((id.clone(), number), round.patch);
        RoundRevision::of_last(&review)
    }

    fn round_diff(&self, id: &ReviewId, round: u32) -> Result<Patch> {
        self.patches
            .get(&(id.clone(), round))
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("no round {round}")))
    }

    fn list_comments(&self, id: &ReviewId, filter: &CommentFilter) -> Result<Vec<Chain>> {
        Ok(self.by_id(id)?.chains_by(filter))
    }

    fn get_comment(&self, id: &ReviewId, comment: &CommentId) -> Result<Comment> {
        self.by_id(id)?.comment_owned(comment)
    }

    fn add_comment(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let stamp = self.clock.now();
        self.edit_chain(id, |review| Ok(review.push_chain(anchor, body, by, stamp)))
    }

    fn add_poke(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let stamp = self.clock.now();
        self.edit_chain(id, |review| Ok(review.push_poke(anchor, body, by, stamp)))
    }

    fn reply(
        &mut self,
        id: &ReviewId,
        to: &CommentId,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let stamp = self.clock.now();
        self.edit_chain(id, |review| review.push_reply(to, body, by, stamp))
    }

    fn edit_comment(
        &mut self,
        id: &ReviewId,
        comment: &CommentId,
        body: &str,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |review| {
            review.set_body(comment, body)?;
            Ok(comment.clone())
        })
    }

    fn resolve(
        &mut self,
        id: &ReviewId,
        top_level: &CommentId,
        resolved: bool,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |review| {
            review.set_resolved(top_level, resolved)?;
            Ok(top_level.clone())
        })
    }

    fn set_origin(
        &mut self,
        id: &ReviewId,
        chain: &atm_common::review::ChainId,
        origin: atm_common::review::BlameOrigin,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |review| review.set_origin(chain, origin))
    }

    fn record_rewrite(&mut self, rewrite: &Rewrite) -> Result<RewriteRecording> {
        let id = rewrite.id();
        if self.rewrites.iter().any(|r| r.id() == id) {
            return Ok(RewriteRecording::AlreadyRecorded);
        }
        self.rewrites.push(rewrite.clone());
        self.rewrites.sort_by_key(Rewrite::id);
        self.changes += 1;
        Ok(RewriteRecording::Recorded)
    }

    fn rewrites(&self) -> Result<Vec<Rewrite>> {
        Ok(self.rewrites.clone())
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let id = self.next_listener.fetch_add(1, Ordering::Relaxed);
        self.listeners
            .lock()
            .map_err(|_| Error::failed("the review store's listeners are poisoned"))?
            .push((id, on_change));
        Ok(Subscription::new(ListenerGuard(self.listeners.clone(), id)))
    }

    fn revision(&self) -> atm_common::Revision {
        atm_common::Revision::counted(self.changes)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::MemoryStore;
    use crate::model::{Actor, Anchor, CommentId, Patch, ReviewId, RoundKind, Status};
    use crate::store::{NewReview, NewRound, ReviewStore};
    use crate::store_contract as contract;

    #[test]
    fn an_empty_store_lists_and_finds_nothing() {
        contract::an_empty_store_lists_and_finds_nothing(&mut MemoryStore::new());
    }

    #[test]
    fn a_new_review_is_kept_numbered_with_its_first_round() {
        contract::a_new_review_is_kept_numbered_with_its_first_round(&mut MemoryStore::new());
    }

    #[test]
    fn a_new_live_review_is_kept_with_its_baseline_and_no_round() {
        contract::a_new_live_review_is_kept_with_its_baseline_and_no_round(&mut MemoryStore::new());
    }

    #[test]
    fn reviews_are_listed_newest_first_and_filtered() {
        contract::reviews_are_listed_newest_first_and_filtered(&mut MemoryStore::new());
    }

    #[test]
    fn a_reviews_header_and_rounds_are_changed_as_asked() {
        contract::a_reviews_header_and_rounds_are_changed_as_asked(&mut MemoryStore::new());
    }

    #[test]
    fn comments_are_kept_replied_to_edited_and_resolved() {
        contract::comments_are_kept_replied_to_edited_and_resolved(&mut MemoryStore::new());
    }

    #[test]
    fn writes_answer_with_what_they_changed_and_the_version() {
        contract::writes_answer_with_what_they_changed_and_the_version(&mut MemoryStore::new());
    }

    #[test]
    fn every_method_on_a_review_it_hasnt_is_not_found() {
        contract::every_method_on_a_review_it_hasnt_is_not_found(&mut MemoryStore::new());
    }

    #[test]
    fn rewrites_are_recorded_once_by_name_and_listed_by_it() {
        contract::rewrites_are_recorded_once_by_name_and_listed_by_it(&mut MemoryStore::new());
    }

    /// A write that fails tells no one; every subscription is told of one that succeeds, each until it is dropped.
    #[test]
    fn only_a_write_that_succeeds_tells_and_each_subscription_until_it_is_dropped() {
        let mut store = MemoryStore::new();
        let counter = || {
            let told = Arc::new(AtomicUsize::new(0));
            let count = told.clone();
            let on_change: atm_common::subscription::OnChange = Arc::new(move || {
                count.fetch_add(1, Ordering::Relaxed);
            });
            (told, on_change)
        };
        let (first, on_first) = counter();
        let (second, on_second) = counter();
        let keep = store.subscribe(on_first).unwrap();
        let dropped = store.subscribe(on_second).unwrap();
        let by = Actor::from("claude:A");
        let header = store
            .create_review(NewReview {
                title: "One".into(),
                summary: String::new(),
                tasks: Vec::new(),
                author: Some(by.clone()),
                reviewers: Vec::new(),
                baseline: None,
                status: Status::Waiting,
                first: NewRound {
                    kind: RoundKind::Files,
                    submodule: None,
                    files: Vec::new(),
                    patch: Patch::default(),
                    by: by.clone(),
                    note: None,
                },
            })
            .unwrap();
        assert_eq!(
            (
                first.load(Ordering::Relaxed),
                second.load(Ordering::Relaxed)
            ),
            (1, 1)
        );
        drop(dropped);
        // Refused: no such review, no such comment
        let gone = ReviewId("gone".into());
        assert!(store.set_status(&gone, Status::Closed, &by).is_err());
        assert!(
            store
                .reply(&header.id, &CommentId("c9".into()), "x", &by)
                .is_err()
        );
        assert_eq!(first.load(Ordering::Relaxed), 1);
        store
            .add_comment(&header.id, Anchor::default(), "Fine.", &by)
            .unwrap();
        assert_eq!(
            (
                first.load(Ordering::Relaxed),
                second.load(Ordering::Relaxed)
            ),
            (2, 1)
        );
        drop(keep);
    }

    /// What it keeps is stamped by its clock: a review's creation and update, a round, a comment
    #[test]
    fn what_it_keeps_is_stamped_by_its_clock() {
        let clock = Arc::new(atm_common::FixedClock::at_iso("2026-05-01T08:00:00Z"));
        let mut store = MemoryStore::new().with_clock(clock.clone());
        let by = Actor::from("claude:A");
        let round = || NewRound {
            kind: RoundKind::Files,
            submodule: None,
            files: Vec::new(),
            patch: Patch::default(),
            by: by.clone(),
            note: None,
        };
        let header = store
            .create_review(NewReview {
                title: "One".into(),
                summary: String::new(),
                tasks: Vec::new(),
                author: Some(by.clone()),
                reviewers: Vec::new(),
                baseline: None,
                status: Status::Waiting,
                first: round(),
            })
            .unwrap();
        assert_eq!(header.updated.to_string(), "2026-05-01T08:00:00Z");
        clock.advance(std::time::Duration::from_mins(1));
        store.add_round(&header.id, round()).unwrap();
        let comment = store
            .add_comment(&header.id, Anchor::default(), "Fine.", &by)
            .unwrap()
            .comment;
        let review = store.get_review(&header.reference).unwrap();
        let later = atm_common::Instant::parse("2026-05-01T08:01:00Z").unwrap();
        assert_eq!(review.header.updated, later);
        assert_eq!(review.rounds.last().unwrap().at, later);
        assert_eq!(store.get_comment(&header.id, &comment).unwrap().at, later);
    }
}
