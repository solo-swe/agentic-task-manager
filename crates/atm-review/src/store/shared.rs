use std::sync::{Arc, Mutex, MutexGuard};

use atm_common::review::ChainId;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Result, TaskHandle};

use super::{
    ChainRevision, ReviewFilter, ReviewRevision, ReviewStore, RoundRevision, UnreadableReview,
};
use crate::code_review::{
    Anchor, ChainPlace, CodeReview, CommentContent, CommitId, LiveReview, ReviewData,
    ReviewIdentity, ReviewModel, RoundContent,
};
use crate::model::{Actor, CommentId, ReviewId, ReviewRef};

fn locked<S: ?Sized>(store: &Mutex<S>) -> MutexGuard<'_, S> {
    store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

macro_rules! held_store {
    ($holder:ty, $this:ident => $get:expr, $get_mut:expr) => {
        impl<S: ReviewStore + ?Sized> ReviewStore for $holder {
            fn list(&self, filter: &ReviewFilter) -> Result<Vec<ReviewModel>> {
                let $this = self;
                $get.list(filter)
            }
            fn outlines(&self, filter: &ReviewFilter) -> Result<Vec<super::ReviewOutline>> {
                let $this = self;
                $get.outlines(filter)
            }
            fn listed(&self, filter: &ReviewFilter) -> Result<Vec<super::ReviewEntry>> {
                let $this = self;
                $get.listed(filter)
            }
            fn branch_of(&self, id: &ReviewId) -> Result<Option<atm_common::BranchName>> {
                let $this = self;
                $get.branch_of(id)
            }
            fn review(&self, reference: &ReviewRef) -> Result<ReviewModel> {
                let $this = self;
                $get.review(reference)
            }
            fn statuses(&self, ids: &[ReviewId]) -> Result<super::ReviewStatusReport> {
                let $this = self;
                $get.statuses(ids)
            }
            fn create_code(
                &mut self,
                review: CodeReview,
                first: RoundContent,
            ) -> Result<ReviewModel> {
                let $this = self;
                $get_mut.create_code(review, first)
            }
            fn create_live(&mut self, review: LiveReview) -> Result<ReviewModel> {
                let $this = self;
                $get_mut.create_live(review)
            }
            fn set_data(&mut self, id: &ReviewId, data: ReviewData) -> Result<ReviewRevision> {
                let $this = self;
                $get_mut.set_data(id, data)
            }
            fn set_covers(
                &mut self,
                id: &ReviewId,
                covers: Vec<TaskHandle>,
            ) -> Result<ReviewRevision> {
                let $this = self;
                $get_mut.set_covers(id, covers)
            }
            fn set_baseline(
                &mut self,
                id: &ReviewId,
                baseline: CommitId,
            ) -> Result<ReviewRevision> {
                let $this = self;
                $get_mut.set_baseline(id, baseline)
            }
            fn add_round(&mut self, id: &ReviewId, round: RoundContent) -> Result<RoundRevision> {
                let $this = self;
                $get_mut.add_round(id, round)
            }
            fn add_chain(
                &mut self,
                id: &ReviewId,
                chain: ChainId,
                place: ChainPlace,
                first: CommentContent,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.add_chain(id, chain, place, first)
            }
            fn reply(
                &mut self,
                id: &ReviewId,
                chain: &ChainId,
                reply: CommentContent,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.reply(id, chain, reply)
            }
            fn edit_comment(
                &mut self,
                id: &ReviewId,
                content: CommentContent,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.edit_comment(id, content)
            }
            fn remove_comment(
                &mut self,
                id: &ReviewId,
                comment: &CommentId,
            ) -> Result<ReviewRevision> {
                let $this = self;
                $get_mut.remove_comment(id, comment)
            }
            fn resolve(
                &mut self,
                id: &ReviewId,
                chain: &ChainId,
                by: Option<Actor>,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.resolve(id, chain, by)
            }
            fn set_anchor(
                &mut self,
                id: &ReviewId,
                chain: &ChainId,
                anchor: Anchor,
            ) -> Result<ChainRevision> {
                let $this = self;
                $get_mut.set_anchor(id, chain, anchor)
            }
            fn import(&mut self, review: ReviewModel) -> Result<ReviewModel> {
                let $this = self;
                $get_mut.import(review)
            }
            fn import_all(&mut self, reviews: Vec<ReviewModel>) -> Result<usize> {
                let $this = self;
                $get_mut.import_all(reviews)
            }
            fn sync(
                &self,
                urgency: atm_common::sync_status::SyncUrgency,
            ) -> Result<atm_common::sync_status::SyncOutcome> {
                let $this = self;
                $get.sync(urgency)
            }
            fn keep_synced(&self) -> Result<Option<Subscription>> {
                let $this = self;
                $get.keep_synced()
            }
            fn write_as(&mut self, author: &Actor) {
                let $this = self;
                $get_mut.write_as(author);
            }
            fn data_files(&self) -> Vec<String> {
                let $this = self;
                $get.data_files()
            }
            fn config_problems(&self) -> Vec<String> {
                let $this = self;
                $get.config_problems()
            }
            fn health(&self) -> atm_common::StoreFindings {
                let $this = self;
                $get.health()
            }
            fn unreached(&self) -> Option<String> {
                let $this = self;
                $get.unreached()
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
            fn waiting_on(&self, me: &Actor) -> Result<Vec<crate::waiting::WaitingReview>> {
                let $this = self;
                $get.waiting_on(me)
            }
            fn problems(&self) -> Result<Vec<String>> {
                let $this = self;
                $get.problems()
            }
            fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
                let $this = self;
                $get.unreadable()
            }
            fn revision(&self) -> atm_common::Revision {
                let $this = self;
                $get.revision()
            }
            fn added_in(&self, review: &ReviewIdentity) -> Option<atm_common::ObjectId> {
                let $this = self;
                $get.added_in(review)
            }
            fn as_committed(
                &self,
                vcs: &atm_vcs::Vcs,
                review: &ReviewModel,
                base: &atm_common::ObjectId,
                tip: &atm_common::ObjectId,
            ) -> Option<ReviewModel> {
                let $this = self;
                $get.as_committed(vcs, review, base, tip)
            }
            fn at_commit(
                &self,
                vcs: &atm_vcs::Vcs,
                review: &ReviewModel,
                at: &atm_common::ObjectId,
            ) -> Option<ReviewModel> {
                let $this = self;
                $get.at_commit(vcs, review, at)
            }
            fn convert_older(
                &mut self,
                vcs: &atm_vcs::Vcs,
            ) -> Result<Vec<super::ReviewConversion>> {
                let $this = self;
                $get_mut.convert_older(vcs)
            }
            fn reach(&self) -> super::ReviewReach {
                let $this = self;
                $get.reach()
            }
        }
    };
}

held_store!(Box<S>, this => (**this), (**this));
held_store!(Arc<Mutex<S>>, this => locked(this), locked(this));

#[cfg(test)]
mod tests;
