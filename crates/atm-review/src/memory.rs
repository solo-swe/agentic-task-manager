//! A review store in memory, for tests: everything a store keeps, nothing kept past it. Numbers go up from 1, and a
//! write tells its subscriptions (as atm-db's memory store does).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use atm_common::review::ChainId;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Clock, Error, FixedClock, Instant, Result, TaskHandle};

use crate::code_review::{
    Anchor, ChainPlace, CodeReview, CommentContent, CommitId, LiveReview, ReviewData, ReviewModel,
    Rewrite, RoundContent,
};
use crate::folder::format::ReviewRecord;
use crate::model::{Actor, CommentId, Review, ReviewId, ReviewRef};
use crate::store::{
    ChainRevision, HeaderRevision, ReviewFilter, ReviewStore, RewriteRecording, RoundRevision,
};

type Listeners = Arc<Mutex<Vec<(u64, OnChange)>>>;

/// Reviews in memory, in ADR-018's model ([`ReviewRecord`]), served in atm's shapes ([`crate::wire`]), stamped by its
/// clock's time: a fixed one unless given another ([`MemoryStore::with_clock`]: the test runtime's), never the
/// system's (ATM-987).
pub struct MemoryStore {
    reviews: Vec<ReviewRecord>,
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

    /// The same store, holding `record` as a store reads one back: a review an older atm opened, as `atm db migrate`
    /// converted it.
    #[must_use]
    pub fn holding(mut self, record: ReviewRecord) -> Self {
        self.reviews.push(record);
        self
    }

    /// The same store, its reviews stamped by `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// A review as served: in atm's shapes, under its reference (numbers are the store's own, never shared).
    fn served(record: &ReviewRecord) -> Review {
        crate::wire::review(&record.review)
    }

    /// Apply `edit` to a review (given the time it is stamped with), mark it updated and tell the subscriptions; a
    /// refused edit leaves it as it was. What `edit` gave, and the review as kept.
    fn edit<T>(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, Instant) -> Result<T>,
    ) -> Result<(T, Review)> {
        let stamp = self.clock.now();
        let record = self
            .reviews
            .iter_mut()
            .find(|r| &r.review.identity().id == id)
            .ok_or_else(|| Error::NotFound(format!("no review {}", id.0)))?;
        let mut changed = record.clone();
        let out = edit(&mut changed, stamp)?;
        changed.data_mut().updated = stamp;
        *record = changed;
        let served = Self::served(record);
        self.changes += 1;
        tell(&self.listeners);
        Ok((out, served))
    }

    /// A change to a review's header, as [`Self::edit`] makes it; the header and version it left.
    fn edit_header(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord) -> Result<()>,
    ) -> Result<HeaderRevision> {
        let ((), review) = self.edit(id, |record, _| edit(record))?;
        Ok(HeaderRevision::of(&review))
    }

    /// A change to a comment, as [`Self::edit`] makes it, `edit` giving the comment it wrote; that comment's chain and
    /// the version it left.
    fn edit_chain(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, Instant) -> Result<CommentId>,
    ) -> Result<ChainRevision> {
        let (comment, review) = self.edit(id, edit)?;
        Ok(ChainRevision::of(&review, comment))
    }

    /// The number a new review gets: one past the highest.
    fn next_number(&self) -> u32 {
        self.reviews
            .iter()
            .map(|r| r.review.identity().number)
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Keeps a new review and tells the subscriptions; the review as kept.
    fn keep(&mut self, record: ReviewRecord) -> ReviewModel {
        let kept = record.review.clone();
        self.reviews.push(record);
        self.changes += 1;
        tell(&self.listeners);
        kept
    }
}

impl ReviewStore for MemoryStore {
    fn list(&self, filter: &ReviewFilter) -> Result<Vec<ReviewModel>> {
        Ok(crate::store::newest_first(
            filter,
            self.reviews.iter().map(|r| r.review.clone()),
        ))
    }

    fn review(&self, reference: &ReviewRef) -> Result<ReviewModel> {
        self.reviews
            .iter()
            .find(|r| {
                let identity = r.review.identity();
                identity.reference == *reference || identity.id.0 == reference.0
            })
            .map(|r| r.review.clone())
            .ok_or_else(|| Error::NotFound(format!("no review {reference}")))
    }

    fn create_code(&mut self, review: CodeReview, first: RoundContent) -> Result<ReviewModel> {
        let record = ReviewRecord::opened(review, first, self.next_number(), self.clock.now())?;
        Ok(self.keep(record))
    }

    fn create_live(&mut self, review: LiveReview) -> Result<ReviewModel> {
        let record = ReviewRecord::opened_live(review, self.next_number(), self.clock.now())?;
        Ok(self.keep(record))
    }

    fn set_data(&mut self, id: &ReviewId, data: ReviewData) -> Result<HeaderRevision> {
        self.edit_header(id, |record| {
            record.set_data(data);
            Ok(())
        })
    }

    fn set_covers(&mut self, id: &ReviewId, covers: Vec<TaskHandle>) -> Result<HeaderRevision> {
        self.edit_header(id, |record| record.set_covers(covers))
    }

    fn set_baseline(&mut self, id: &ReviewId, baseline: CommitId) -> Result<HeaderRevision> {
        self.edit_header(id, |record| record.set_baseline(baseline))
    }

    fn add_round(&mut self, id: &ReviewId, round: RoundContent) -> Result<RoundRevision> {
        let (_, review) = self.edit(id, |record, at| record.add_round(round, at))?;
        RoundRevision::of_last(&review)
    }

    fn add_chain(
        &mut self,
        id: &ReviewId,
        chain: ChainId,
        place: ChainPlace,
        first: CommentContent,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, at| record.add_chain(chain, place, first, at))
    }

    fn reply(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        reply: CommentContent,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, at| record.reply(chain, reply, at))
    }

    fn edit_comment(&mut self, id: &ReviewId, content: CommentContent) -> Result<ChainRevision> {
        self.edit_chain(id, |record, _| record.edit(content))
    }

    fn remove_comment(&mut self, id: &ReviewId, comment: &CommentId) -> Result<HeaderRevision> {
        let ((), review) = self.edit(id, |record, _| record.remove(comment))?;
        Ok(HeaderRevision::of(&review))
    }

    fn resolve(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        by: Option<Actor>,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, at| record.resolve(chain, by, at))
    }

    fn set_anchor(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        anchor: Anchor,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, _| record.set_anchor(chain, anchor))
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
    /// Memory holds only what this atm made
    fn convert_older(&mut self, _: &atm_vcs::Vcs) -> Result<Vec<crate::store::ReviewConversion>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::MemoryStore;
    use crate::code_review::{CommentKind, ReviewModel};
    use crate::model::{Actor, Anchor, CommentId, Patch, ReviewId, RoundKind, Status};
    use crate::records::{keep_opened, reply_to, round_content, start_chain};
    use crate::store::{NewReview, NewRound, ReviewStore};
    use crate::store_contract as contract;

    /// A review of files `by` opens, with nothing in its first round
    fn new_review(by: &Actor) -> NewReview {
        NewReview {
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
        }
    }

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
    fn a_review_is_read_in_the_model_by_its_reference_or_id() {
        contract::a_review_is_read_in_the_model_by_its_reference_or_id(&mut MemoryStore::new());
    }

    #[test]
    fn reviews_are_listed_newest_first_and_filtered() {
        contract::reviews_are_listed_newest_first_and_filtered(&mut MemoryStore::new());
    }

    #[test]
    fn a_new_review_with_rounds_or_chains_is_refused() {
        contract::a_new_review_with_rounds_or_chains_is_refused(&mut MemoryStore::new());
    }

    #[test]
    fn what_it_keeps_is_stamped_by_the_store() {
        contract::what_it_keeps_is_stamped_by_the_store(&mut MemoryStore::new());
    }

    #[test]
    fn a_taken_id_is_the_next_free_one() {
        contract::a_taken_id_is_the_next_free_one(&mut MemoryStore::new());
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
    fn a_draft_is_a_comment_kept_unserved_until_published() {
        contract::a_draft_is_a_comment_kept_unserved_until_published(&mut MemoryStore::new());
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
        let header = keep_opened(&mut store, &new_review(&by)).unwrap();
        assert_eq!(
            (
                first.load(Ordering::Relaxed),
                second.load(Ordering::Relaxed)
            ),
            (1, 1)
        );
        drop(dropped);
        // Refused: no such review, no such comment
        let review = store.review(&header.reference).unwrap();
        let gone = ReviewId("gone".into());
        assert!(store.set_data(&gone, review.data().clone()).is_err());
        assert!(reply_to(&mut store, &review, &CommentId("c9".into()), "x", &by).is_err());
        assert_eq!(first.load(Ordering::Relaxed), 1);
        start_chain(
            &mut store,
            &review,
            &Anchor::default(),
            CommentKind::Remark,
            "Fine.",
            &by,
        )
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
        let header = keep_opened(&mut store, &new_review(&by)).unwrap();
        assert_eq!(header.updated.to_string(), "2026-05-01T08:00:00Z");
        clock.advance(std::time::Duration::from_mins(1));
        let ReviewModel::Code(code) = store.review(&header.reference).unwrap() else {
            panic!("a code review");
        };
        let next = round_content(&code, &new_review(&by).first).unwrap();
        store.add_round(&header.id, next).unwrap();
        let review = store.review(&header.reference).unwrap();
        let comment = start_chain(
            &mut store,
            &review,
            &Anchor::default(),
            CommentKind::Remark,
            "Fine.",
            &by,
        )
        .unwrap()
        .comment;
        let review = crate::test_support::served(&store, &header.reference).unwrap();
        let later = atm_common::Instant::parse("2026-05-01T08:01:00Z").unwrap();
        assert_eq!(review.header.updated, later);
        assert_eq!(review.rounds.last().unwrap().at, later);
        assert_eq!(review.comment_owned(&comment).unwrap().at, later);
    }
}
