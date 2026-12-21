//! What waits on the user in every project's summary (ATM-606): the store's [`atm_review::ReviewStore::waiting_on`].

use atm_common::Revision;

pub use atm_review::waiting::{WaitReason, WaitingReview, needs, waiting_for};

use super::{Project, reviews};

/// The reviews of the project's own store that wait on the user at the machine, the longest waiting first (the store's
/// `waiting_on`). Its working copies' reviews aren't read: this is for every project's summary, on each refresh. A
/// store that can't be read has none.
#[must_use]
pub fn waiting_reviews(project: &Project) -> Vec<WaitingReview> {
    let (Some(root), Ok(store)) = (project.root(), reviews::store(project)) else {
        return Vec::new();
    };
    // The user at the machine, whatever environment the summary is made in (an agent's shell started the server, say)
    let me = crate::actor::user_identity(project.runtime(), root);
    store.waiting_on(&me).unwrap_or_default()
}

/// What the project's reviews are at (the store's `revision`), for a summary's cache: none without a review store.
#[must_use]
pub fn reviews_stamp(project: &Project) -> Option<Revision> {
    reviews::store(project).ok().map(|s| s.revision())
}
