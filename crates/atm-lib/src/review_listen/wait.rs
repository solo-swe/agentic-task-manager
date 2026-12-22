//! `atm review wait`: until a reviewer submits on a review, or decides it.

use atm_common::WakeUp;

use super::{
    Actor, Arc, Chain, Comment, Duration, HashSet, HeardComment, Project, Receiver, Result,
    ReviewRef, ReviewStore, ReviewSubmission, Status, channel, reviews,
};

/// What [`wait`] waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitFor {
    /// A reviewer submitted: a decision, or a comment on the review as a whole.
    Submitted,
    /// A decision: approved, changes requested, or closed.
    Decision,
}

/// Every comment of a review with the comment it answers (none for a top-level one), depth first.
pub(super) fn with_parents(chain: &Chain) -> Vec<(&Comment, Option<&Comment>)> {
    fn walk<'a>(
        comment: &'a Comment,
        parent: Option<&'a Comment>,
        out: &mut Vec<(&'a Comment, Option<&'a Comment>)>,
    ) {
        out.push((comment, parent));
        for reply in &comment.replies {
            walk(reply, Some(comment), out);
        }
    }
    let mut out = Vec::new();
    for comment in &chain.comments {
        walk(comment, None, &mut out);
    }
    out
}

pub(super) fn decided(status: Status) -> bool {
    status.is_decision()
}

/// Be told of the store's changes on the returned channel, while the subscription (the first value) is kept.
pub(super) fn listen(
    store: &dyn ReviewStore,
) -> Result<(atm_common::subscription::Subscription, Receiver<()>)> {
    let (sent, received) = channel();
    let subscription = store.subscribe(Arc::new(move || {
        let _ = sent.send(());
    }))?;
    Ok((subscription, received))
}

/// Wait until a review is submitted on (or decided), or `timeout`: what happened (its header and the comments added
/// meanwhile by others than `me`), none on the timeout. A review already decided answers at once.
///
/// # Errors
/// No such review, or the reviews can't be read or watched.
pub fn wait(
    project: &Project,
    reference: &ReviewRef,
    until: WaitFor,
    timeout: Duration,
    me: &Actor,
) -> Result<Option<ReviewSubmission>> {
    let store = reviews::store(project)?;
    let start = atm_review::wire::review(&store.review(reference)?);
    let seen: HashSet<String> = start.comments().map(|c| c.id.0.clone()).collect();
    let (_subscription, told) = listen(&store)?;
    let clock = project.clock();
    let mut left = timeout;
    // Looked at once, then each time the reviews change (ATM-727): never on a timer
    let mut look = true;
    loop {
        if !look {
            if left.is_zero() {
                return Ok(None);
            }
            match clock.wait(&told, left) {
                WakeUp::Told { after } => {
                    left = left.saturating_sub(after);
                    look = true;
                }
                WakeUp::TimeUp => left = Duration::ZERO,
            }
            continue;
        }
        while told.try_recv().is_ok() {}
        look = false;
        let review =
            atm_review::wire::review(&store.review(&ReviewRef(start.header.id.0.clone()))?);
        let new: Vec<HeardComment> = review
            .chains
            .iter()
            .flat_map(|chain| {
                with_parents(chain)
                    .into_iter()
                    .filter(|(c, _)| !seen.contains(&c.id.0) && c.author != *me)
                    .map(|(c, parent)| HeardComment::of(&review.header, chain, c, parent, None))
                    .collect::<Vec<_>>()
            })
            .collect();
        let status = review.header.status;
        let done = decided(status)
            && (status != start.header.status || decided(start.header.status))
            || (until == WaitFor::Submitted
                && review.chains.iter().any(|chain| {
                    chain.anchor.path.is_none()
                        && chain
                            .comments
                            .iter()
                            .any(|c| !seen.contains(&c.id.0) && c.author != *me)
                }));
        if done {
            return Ok(Some(ReviewSubmission {
                review: review.header,
                comments: new,
            }));
        }
    }
}
