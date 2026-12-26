use atm_common::WakeUp;
use atm_common::review::ReviewVersion;

use super::{
    Actor, Arc, Chain, Comment, Duration, HashSet, HeardComment, Project, Receiver, Result,
    ReviewModel, ReviewRef, ReviewStore, ReviewSubmission, Status, channel, reviews,
};

/// What [`wait`] waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitFor {
    /// A reviewer submitted: a decision, or a comment on the review as a whole.
    Submitted,
    /// A decision: approved, changes requested, or closed.
    Decision,
}

fn unheard<'a>(
    chain: &'a Chain,
    seen: &HashSet<String>,
    me: &Actor,
) -> Vec<(&'a Comment, Option<&'a Comment>)> {
    chain
        .published()
        .into_iter()
        .filter(|(c, _)| !seen.contains(&c.content.id.0) && c.content.author != *me)
        .collect()
}

pub(super) fn decided(status: Status) -> bool {
    status.is_decision()
}

pub(super) fn listen(
    store: &dyn ReviewStore,
) -> Result<(atm_common::subscription::Subscription, Receiver<()>)> {
    let (sent, received) = channel();
    let subscription = store.subscribe(Arc::new(move || {
        let _ = sent.send(());
    }))?;
    Ok((subscription, received))
}

/// Wait until the review `reference` is at a version other than `since`, or `timeout`, looking again each time `told`
/// says its store changed: its version then, none on the timeout. Without `since`, its version at once.
///
/// # Errors
/// No such review, or the reviews can't be read.
pub fn changed_from(
    project: &Project,
    reference: &ReviewRef,
    since: Option<ReviewVersion>,
    told: &Receiver<()>,
    timeout: Duration,
) -> Result<Option<ReviewVersion>> {
    let store = reviews::store(project)?;
    let clock = project.clock();
    let mut left = timeout;
    loop {
        while told.try_recv().is_ok() {}
        let now = store.review(reference)?.version();
        if since != Some(now) {
            return Ok(Some(now));
        }
        if left.is_zero() {
            return Ok(None);
        }
        match clock.wait(told, left) {
            WakeUp::Told { after } => left = left.saturating_sub(after),
            WakeUp::TimeUp => return Ok(None),
        }
    }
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
    let start = store.review(reference)?;
    let heard_of = |review: &ReviewModel| -> Vec<String> {
        review
            .chains()
            .iter()
            .flat_map(Chain::published)
            .map(|(c, _)| c.content.id.0.clone())
            .collect()
    };
    let seen: HashSet<String> = heard_of(&start).into_iter().collect();
    let (id, started_as) = (start.identity().id.clone(), start.data().status);
    let (_subscription, told) = listen(&store)?;
    let clock = project.clock();
    let mut left = timeout;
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
        let review = store.review(&ReviewRef(id.0.clone()))?;
        let others = |chain| unheard(chain, &seen, me);
        let new: Vec<HeardComment> = review
            .chains()
            .iter()
            .flat_map(|chain| {
                others(chain).into_iter().map(|(c, answered)| {
                    HeardComment::of(review.identity(), chain, c, answered, None)
                })
            })
            .collect();
        let status = review.data().status;
        let done = decided(status) && (status != started_as || decided(started_as))
            || (until == WaitFor::Submitted
                && review
                    .chains()
                    .iter()
                    .any(|chain| chain.place.anchor.path().is_none() && !others(chain).is_empty()));
        if done {
            return Ok(Some(ReviewSubmission {
                review: atm_review::wire::header(&review),
                comments: new,
            }));
        }
    }
}
