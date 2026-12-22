//! A project's reviews read beside its repository (ADR-018 §7): a commit round's folder holds its commit and nothing
//! about its diff, so every review read through here has its commit rounds' files derived from their commits
//! ([`with_commit_files`]); what is written goes to the store as it is.

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Result, TaskHandle};
use atm_vcs::Vcs;

use super::{
    ChainRevision, CommentFilter, HeaderRevision, NewLiveReview, NewReview, NewRound, ReviewFilter,
    ReviewStore, RoundRevision, UnreadableReview,
};
use crate::model::{
    Actor, Anchor, Chain, Comment, CommentId, Patch, Review, ReviewHeader, ReviewId, ReviewRef,
    Round, Status, Takeover,
};
use crate::rounds::with_commit_files;

/// The reviews `store` holds, of the project whose version control is `vcs`.
pub struct RepositoryReviews<S> {
    store: S,
    vcs: Vcs,
}

impl<S: ReviewStore> RepositoryReviews<S> {
    /// `store`'s reviews, their commit rounds' files derived in `vcs`.
    pub fn new(store: S, vcs: Vcs) -> Self {
        Self { store, vcs }
    }

    fn derived(&self, mut review: Review) -> Review {
        with_commit_files(&self.vcs, &mut review);
        review
    }
}

impl<S: ReviewStore> ReviewStore for RepositoryReviews<S> {
    fn list_reviews(&self, filter: &ReviewFilter) -> Result<Vec<ReviewHeader>> {
        self.store.list_reviews(filter)
    }
    fn listed(&self, filter: &ReviewFilter) -> Result<Vec<super::ReviewEntry>> {
        self.store.listed(filter)
    }
    fn get_review(&self, reference: &ReviewRef) -> Result<Review> {
        Ok(self.derived(self.store.get_review(reference)?))
    }
    fn review(&self, reference: &ReviewRef) -> Result<crate::code_review::ReviewModel> {
        self.store.review(reference)
    }
    fn create_review(&mut self, new: NewReview) -> Result<ReviewHeader> {
        self.store.create_review(new)
    }
    fn create_live_review(&mut self, new: NewLiveReview) -> Result<ReviewHeader> {
        self.store.create_live_review(new)
    }
    fn set_status(&mut self, id: &ReviewId, status: Status, by: &Actor) -> Result<HeaderRevision> {
        self.store.set_status(id, status, by)
    }
    fn edit_summary(
        &mut self,
        id: &ReviewId,
        title: &str,
        summary: &str,
    ) -> Result<HeaderRevision> {
        self.store.edit_summary(id, title, summary)
    }
    fn set_tasks(&mut self, id: &ReviewId, tasks: Vec<TaskHandle>) -> Result<HeaderRevision> {
        self.store.set_tasks(id, tasks)
    }
    fn set_author(&mut self, id: &ReviewId, author: &Actor) -> Result<HeaderRevision> {
        self.store.set_author(id, author)
    }
    fn take_over(&mut self, id: &ReviewId, takeover: &Takeover) -> Result<HeaderRevision> {
        self.store.take_over(id, takeover)
    }
    fn set_baseline(
        &mut self,
        id: &ReviewId,
        baseline: &atm_common::ObjectId,
    ) -> Result<HeaderRevision> {
        self.store.set_baseline(id, baseline)
    }
    fn add_round(&mut self, id: &ReviewId, round: NewRound) -> Result<RoundRevision> {
        self.store.add_round(id, round)
    }
    fn round_diff(&self, id: &ReviewId, round: u32) -> Result<Patch> {
        self.store.round_diff(id, round)
    }
    fn list_comments(&self, id: &ReviewId, filter: &CommentFilter) -> Result<Vec<Chain>> {
        self.store.list_comments(id, filter)
    }
    fn get_comment(&self, id: &ReviewId, comment: &CommentId) -> Result<Comment> {
        self.store.get_comment(id, comment)
    }
    fn add_comment(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.store.add_comment(id, anchor, body, by)
    }
    fn add_poke(
        &mut self,
        id: &ReviewId,
        anchor: Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.store.add_poke(id, anchor, body, by)
    }
    fn reply(
        &mut self,
        id: &ReviewId,
        to: &CommentId,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.store.reply(id, to, body, by)
    }
    fn edit_comment(
        &mut self,
        id: &ReviewId,
        comment: &CommentId,
        body: &str,
    ) -> Result<ChainRevision> {
        self.store.edit_comment(id, comment, body)
    }
    fn resolve(
        &mut self,
        id: &ReviewId,
        top_level: &CommentId,
        resolved: bool,
        by: &Actor,
    ) -> Result<ChainRevision> {
        self.store.resolve(id, top_level, resolved, by)
    }
    fn set_origin(
        &mut self,
        id: &ReviewId,
        chain: &atm_common::review::ChainId,
        origin: atm_common::review::BlameOrigin,
    ) -> Result<ChainRevision> {
        self.store.set_origin(id, chain, origin)
    }
    fn record_rewrite(
        &mut self,
        rewrite: &crate::code_review::Rewrite,
    ) -> Result<super::RewriteRecording> {
        self.store.record_rewrite(rewrite)
    }
    fn rewrites(&self) -> Result<Vec<crate::code_review::Rewrite>> {
        self.store.rewrites()
    }
    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        self.store.subscribe(on_change)
    }
    fn reviews(&self) -> Result<Vec<Review>> {
        Ok(self
            .store
            .reviews()?
            .into_iter()
            .map(|review| self.derived(review))
            .collect())
    }
    fn problems(&self) -> Result<Vec<String>> {
        self.store.problems()
    }
    fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
        self.store.unreadable()
    }
    fn first_round(&self, header: &ReviewHeader) -> Option<Round> {
        let review = self.get_review(&ReviewRef(header.id.0.clone())).ok()?;
        review.rounds.into_iter().find(|r| r.number == 1)
    }
    fn revision(&self) -> atm_common::Revision {
        self.store.revision()
    }
    fn added_in(&self, header: &ReviewHeader) -> Option<atm_common::ObjectId> {
        self.store.added_in(header)
    }
    fn as_committed(
        &self,
        vcs: &Vcs,
        review: &Review,
        base: &atm_common::ObjectId,
        tip: &atm_common::ObjectId,
    ) -> Option<Review> {
        self.store.as_committed(vcs, review, base, tip)
    }
    fn convert_older(&mut self, vcs: &Vcs) -> Result<Vec<super::ReviewConversion>> {
        self.store.convert_older(vcs)
    }
}

#[cfg(test)]
mod tests;
