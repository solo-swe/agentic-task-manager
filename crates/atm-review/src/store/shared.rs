//! A store held another way is a store too: boxed (whatever kind it is), or shared by its holders, each call made
//! under its lock (as file stores on one folder share what they read and write).

use std::sync::{Arc, Mutex, MutexGuard};

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Result, TaskHandle};

use super::{
    ChainRevision, CommentFilter, HeaderRevision, NewLiveReview, NewReview, NewRound, ReviewFilter,
    ReviewStore, RoundRevision, UnreadableReview,
};
use crate::model::{
    Actor, Anchor, Chain, Comment, CommentId, Patch, Review, ReviewHeader, ReviewId, ReviewRef,
    Round, Status, Takeover,
};

/// The shared store, locked for one call; a lock a panic left behind is still the store's.
fn locked<S: ?Sized>(store: &Mutex<S>) -> MutexGuard<'_, S> {
    store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `impl ReviewStore for $holder`, each method the held store's, reached by `$get` (shared) and `$get_mut`
/// (exclusive).
macro_rules! held_store {
    ($holder:ty, $this:ident => $get:expr, $get_mut:expr) => {
        impl<S: ReviewStore + ?Sized> ReviewStore for $holder {
            fn list_reviews(&self, filter: &ReviewFilter) -> Result<Vec<ReviewHeader>> {
                let $this = self;
                $get.list_reviews(filter)
            }
            fn listed(&self, filter: &ReviewFilter) -> Result<Vec<super::ReviewEntry>> {
                let $this = self;
                $get.listed(filter)
            }
            fn get_review(&self, reference: &ReviewRef) -> Result<Review> {
                let $this = self;
                $get.get_review(reference)
            }
            fn review(&self, reference: &ReviewRef) -> Result<crate::code_review::ReviewModel> {
                let $this = self;
                $get.review(reference)
            }
            fn create_review(&mut self, new: NewReview) -> Result<ReviewHeader> {
                let $this = self;
                $get_mut.create_review(new)
            }
            fn create_live_review(&mut self, new: NewLiveReview) -> Result<ReviewHeader> {
                let $this = self;
                $get_mut.create_live_review(new)
            }
            fn set_status(
                &mut self,
                id: &ReviewId,
                status: Status,
                by: &Actor,
            ) -> Result<HeaderRevision> {
                let $this = self;
                $get_mut.set_status(id, status, by)
            }
            fn edit_summary(
                &mut self,
                id: &ReviewId,
                title: &str,
                summary: &str,
            ) -> Result<HeaderRevision> {
                let $this = self;
                $get_mut.edit_summary(id, title, summary)
            }
            fn set_tasks(
                &mut self,
                id: &ReviewId,
                tasks: Vec<TaskHandle>,
            ) -> Result<HeaderRevision> {
                let $this = self;
                $get_mut.set_tasks(id, tasks)
            }
            fn set_author(&mut self, id: &ReviewId, author: &Actor) -> Result<HeaderRevision> {
                let $this = self;
                $get_mut.set_author(id, author)
            }
            fn take_over(&mut self, id: &ReviewId, takeover: &Takeover) -> Result<HeaderRevision> {
                let $this = self;
                $get_mut.take_over(id, takeover)
            }
            fn set_baseline(
                &mut self,
                id: &ReviewId,
                baseline: &atm_common::ObjectId,
            ) -> Result<HeaderRevision> {
                let $this = self;
                $get_mut.set_baseline(id, baseline)
            }
            fn add_round(&mut self, id: &ReviewId, round: NewRound) -> Result<RoundRevision> {
                let $this = self;
                $get_mut.add_round(id, round)
            }
            fn round_diff(&self, id: &ReviewId, round: u32) -> Result<Patch> {
                let $this = self;
                $get.round_diff(id, round)
            }
            fn list_comments(&self, id: &ReviewId, filter: &CommentFilter) -> Result<Vec<Chain>> {
                let $this = self;
                $get.list_comments(id, filter)
            }
            fn get_comment(&self, id: &ReviewId, comment: &CommentId) -> Result<Comment> {
                let $this = self;
                $get.get_comment(id, comment)
            }
            fn add_comment(
                &mut self,
                id: &ReviewId,
                anchor: Anchor,
                body: &str,
                by: &Actor,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.add_comment(id, anchor, body, by)
            }
            fn add_poke(
                &mut self,
                id: &ReviewId,
                anchor: Anchor,
                body: &str,
                by: &Actor,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.add_poke(id, anchor, body, by)
            }
            fn reply(
                &mut self,
                id: &ReviewId,
                to: &CommentId,
                body: &str,
                by: &Actor,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.reply(id, to, body, by)
            }
            fn edit_comment(
                &mut self,
                id: &ReviewId,
                comment: &CommentId,
                body: &str,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.edit_comment(id, comment, body)
            }
            fn resolve(
                &mut self,
                id: &ReviewId,
                top_level: &CommentId,
                resolved: bool,
                by: &Actor,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.resolve(id, top_level, resolved, by)
            }
            fn set_origin(
                &mut self,
                id: &ReviewId,
                chain: &atm_common::review::ChainId,
                origin: atm_common::review::BlameOrigin,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.set_origin(id, chain, origin)
            }
            fn record_rewrite(
                &mut self,
                rewrite: &crate::code_review::Rewrite,
            ) -> Result<super::RewriteRecording> {
                let $this = self;
                $get_mut.record_rewrite(rewrite)
            }
            fn rewrites(&self) -> Result<Vec<crate::code_review::Rewrite>> {
                let $this = self;
                $get.rewrites()
            }
            fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
                let $this = self;
                $get.subscribe(on_change)
            }
            fn reviews(&self) -> Result<Vec<Review>> {
                let $this = self;
                $get.reviews()
            }
            fn problems(&self) -> Result<Vec<String>> {
                let $this = self;
                $get.problems()
            }
            fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
                let $this = self;
                $get.unreadable()
            }
            fn first_round(&self, header: &ReviewHeader) -> Option<Round> {
                let $this = self;
                $get.first_round(header)
            }
            fn revision(&self) -> atm_common::Revision {
                let $this = self;
                $get.revision()
            }
            fn added_in(&self, header: &ReviewHeader) -> Option<atm_common::ObjectId> {
                let $this = self;
                $get.added_in(header)
            }
            fn as_committed(
                &self,
                vcs: &atm_vcs::Vcs,
                review: &Review,
                base: &atm_common::ObjectId,
                tip: &atm_common::ObjectId,
            ) -> Option<Review> {
                let $this = self;
                $get.as_committed(vcs, review, base, tip)
            }
            fn convert_older(
                &mut self,
                vcs: &atm_vcs::Vcs,
            ) -> Result<Vec<super::ReviewConversion>> {
                let $this = self;
                $get_mut.convert_older(vcs)
            }
        }
    };
}

held_store!(Box<S>, this => (**this), (**this));
held_store!(Arc<Mutex<S>>, this => locked(this), locked(this));

#[cfg(test)]
mod tests;
