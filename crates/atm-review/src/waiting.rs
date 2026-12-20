//! What a review waits on whom for (ATM-606, ATM-1147): the list's "needs you", every project's summary, and
//! [`crate::ReviewStore::waiting_on`], which a store with an index answers without reading every review.

use serde::Serialize;

use crate::model::{Actor, Review, ReviewHeader, Status};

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

/// Whether `header` waits on `me`: open or live, with `me` one of its reviewers (anyone but its author when it names
/// none); or sent back, with `me` its author.
#[must_use]
pub fn needs(header: &ReviewHeader, me: &Actor) -> bool {
    let authored = header.author.as_ref() == Some(me);
    if header.status.waits_on_reviewers() {
        if header.reviewers.is_empty() {
            !authored
        } else {
            header.reviewers.contains(me)
        }
    } else {
        header.status == Status::ChangesRequested && authored
    }
}

/// What a review waits on `me` for, if anything: [`WaitReason::Review`] when [`needs`] says so;
/// [`WaitReason::Answered`] when someone else wrote in it after `me` last did, in a review `me` takes part in (its
/// author, a reviewer it names, or one who wrote in it) that isn't decided yet. Nothing is stored of what `me` has
/// seen: a read writes nothing (security I11), and an answer is cleared by answering, or by the review being decided.
#[must_use]
pub fn waiting_for(review: &Review, me: &Actor) -> Option<WaitReason> {
    let header = &review.header;
    if needs(header, me) {
        return Some(WaitReason::Review);
    }
    // Decided, or a draft its author is still putting together (§3.1: waiting on no one)
    if !header.status.in_play() {
        return None;
    }
    // Which came last, by the comments' numbers (c1, c2, … in the order they were written; two in one second have the
    // same time)
    let number = |id: &str| id.trim_start_matches('c').parse::<u64>().unwrap_or(0);
    let (mut mine, mut others): (Option<u64>, Option<u64>) = (None, None);
    for comment in review.comments() {
        let latest = if &comment.author == me {
            &mut mine
        } else {
            &mut others
        };
        *latest = (*latest).max(Some(number(&comment.id.0)));
    }
    let takes_part =
        mine.is_some() || header.author.as_ref() == Some(me) || header.reviewers.contains(me);
    match (others, mine) {
        (Some(_), None) if takes_part => Some(WaitReason::Answered),
        (Some(theirs), Some(own)) if theirs > own => Some(WaitReason::Answered),
        _ => None,
    }
}

/// Of `reviews`, those waiting on `me`, the longest waiting first: what [`crate::ReviewStore::waiting_on`] answers by
/// default.
#[must_use]
pub fn waiting_on(reviews: Vec<Review>, me: &Actor) -> Vec<WaitingReview> {
    let mut waiting: Vec<WaitingReview> = reviews
        .into_iter()
        .filter_map(|r| {
            waiting_for(&r, me).map(|reason| WaitingReview {
                header: r.header,
                reason,
            })
        })
        .collect();
    waiting.sort_by_key(|w| w.header.updated);
    waiting
}

#[cfg(test)]
mod tests;
