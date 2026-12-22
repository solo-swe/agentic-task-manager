//! What a review waits on whom for (ATM-606, ATM-1147): the list's "needs you", every project's summary, and
//! [`crate::ReviewStore::waiting_on`], which a store with an index answers without reading every review.

use serde::Serialize;

use crate::code_review::{CommentState, ReviewData, ReviewModel};
use crate::model::{Actor, ReviewHeader, Status};

/// Why a review waits on someone, served as `"review"` or `"answered"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WaitReason {
    /// Its decision or its next round is theirs ([`needs`]).
    Review,
    /// Someone else wrote in it after they last did, in a review they take part in that isn't decided yet.
    Answered,
}

/// A review that waits on someone, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingReview {
    pub header: ReviewHeader,
    pub reason: WaitReason,
}

/// Whether the review `data` is of waits on `me`: open or live, with `me` one of its reviewers (anyone but its author
/// when it names none); or sent back, with `me` its author.
#[must_use]
pub fn needs(data: &ReviewData, me: &Actor) -> bool {
    let authored = data.author.as_ref() == Some(me);
    if data.status.waits_on_reviewers() {
        if data.reviewers.is_empty() {
            !authored
        } else {
            data.reviewers.contains(me)
        }
    } else {
        data.status == Status::ChangesRequested && authored
    }
}

/// What a review waits on `me` for, if anything: [`WaitReason::Review`] when [`needs`] says so;
/// [`WaitReason::Answered`] when someone else wrote in it after `me` last did, in a review `me` takes part in (its
/// author, a reviewer it names, or one who wrote in it) that isn't decided yet. Nothing is stored of what `me` has
/// seen: a read writes nothing (security I11), and an answer is cleared by answering, or by the review being decided.
#[must_use]
pub fn waiting_for(review: &ReviewModel, me: &Actor) -> Option<WaitReason> {
    let data = review.data();
    if needs(data, me) {
        return Some(WaitReason::Review);
    }
    // Decided, or a draft its author is still putting together (§3.1: waiting on no one)
    if !data.status.in_play() {
        return None;
    }
    // Which came last, by the comments' numbers (c1, c2, … in the order they were written; two in one second have the
    // same time); a draft is its author's alone, written to no one yet
    let number = |id: &str| id.trim_start_matches('c').parse::<u64>().unwrap_or(0);
    let (mut mine, mut others): (Option<u64>, Option<u64>) = (None, None);
    let published = review
        .chains()
        .iter()
        .flat_map(crate::code_review::Chain::comments)
        .filter(|c| c.state == CommentState::Published);
    for comment in published {
        let latest = if &comment.author == me {
            &mut mine
        } else {
            &mut others
        };
        *latest = (*latest).max(Some(number(&comment.id.0)));
    }
    let takes_part =
        mine.is_some() || data.author.as_ref() == Some(me) || data.reviewers.contains(me);
    match (others, mine) {
        (Some(_), None) if takes_part => Some(WaitReason::Answered),
        (Some(theirs), Some(own)) if theirs > own => Some(WaitReason::Answered),
        _ => None,
    }
}

/// Of `reviews`, those waiting on `me`, the longest waiting first: what [`crate::ReviewStore::waiting_on`] answers by
/// default.
#[must_use]
pub fn waiting_on(reviews: &[ReviewModel], me: &Actor) -> Vec<WaitingReview> {
    let mut waiting: Vec<WaitingReview> = reviews
        .iter()
        .filter_map(|r| {
            waiting_for(r, me).map(|reason| WaitingReview {
                header: crate::wire::header(r),
                reason,
            })
        })
        .collect();
    waiting.sort_by_key(|w| w.header.updated);
    waiting
}

#[cfg(test)]
mod tests;
