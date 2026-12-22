//! Taking a review over (ATM-1155, ATM-1156, docs/review-ownership-design.md §2.2): its taker becomes its worker,
//! answering it from then on (its rounds, its comments), so a review outlives the session that opened it. A take is
//! recorded on the review (whom from, when) and as a note on each of its tasks; the one it was taken from is told by
//! its watch, or at its next command; the taker's watch starts the review where theirs was. Taking never refuses for a
//! worker that still listens (ADR-017 §4: inform, never refuse): it says so.

use serde::Serialize;

use atm_common::TaskId;

use super::{
    Actor, Error, Project, Result, ReviewFilter, ReviewModel, ReviewRef, ReviewStore, Status,
    key_of_id, names_task, store,
};
use crate::review_listen::{ReviewListener, listener, unlistened};

/// A review taken over, and whom from: who answered it, as this machine knew whether they listened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Adoption {
    pub review: ReviewRef,
    pub from: ReviewListener,
}

/// `by` takes `review` over, now.
fn take(project: &mut Project, review: &ReviewModel, by: &Actor) -> Result<Adoption> {
    let identity = review.identity();
    let take = review.data().taken_by(by, project.now());
    let from = listener(project, review.data());
    atm_review::records::change_data(&mut *store(project)?, review, |data| {
        data.worker = Some(take.clone());
    })?;
    if let Some(former) = &take.from {
        crate::review_listen::carry_cursor(project, &identity.id, former, by)?;
    }
    let note = match &take.from {
        Some(former) => format!("{} taken over by {by} from {former}", identity.reference),
        None => format!("{} taken over by {by}", identity.reference),
    };
    // On its tasks in the task list; one archived or gone keeps no note
    for key in review.covers() {
        let Ok(id) = project.resolve_task(&key.to_string()) else {
            continue;
        };
        if project.store().get_task(&id)?.is_some() {
            crate::changes::add_task_note(project, &id, &note)?;
        }
    }
    Ok(Adoption {
        review: identity.reference.clone(),
        from,
    })
}

/// Taking a task takes its open reviews (ATM-1155): the agent that starts it answers them from then on. A person's
/// start takes none (a person adopts one, [`adopt`]); a review the agent answers already is left as it is. The
/// reviews taken.
///
/// # Errors
/// A store error.
pub(crate) fn take_reviews(project: &mut Project, id: &TaskId) -> Result<Vec<Adoption>> {
    if !project.by_agent() {
        return Ok(Vec::new());
    }
    let by = project.review_actor();
    let key = key_of_id(project, id);
    let reviews = store(project)?;
    let named: Vec<ReviewModel> = reviews
        .list(&ReviewFilter::default())?
        .into_iter()
        .filter(|r| r.data().answerable() && r.data().answered_by() != Some(&by))
        .filter(|r| names_task(project, Some(&*reviews), r, &key))
        .collect();
    drop(reviews);
    named.iter().map(|r| take(project, r, &by)).collect()
}

/// `atm review adopt CR-7` (ATM-1156): whoever runs it takes the review over, a person too, whether or not its
/// worker still listens.
///
/// # Errors
/// No such review; refused for a live or ended review, or one its runner answers already.
pub fn adopt(project: &mut Project, reference: &ReviewRef) -> Result<Adoption> {
    let review = store(project)?.review(reference)?;
    let data = review.data();
    if data.status == Status::Live {
        return Err(Error::Refused(format!(
            "{reference} is a live review: it follows the working copy it was opened on, and no one takes it over"
        )));
    }
    if data.status.ended() {
        return Err(Error::Refused(format!(
            "{reference} is {}: an ended review has nothing left to answer",
            data.status.name().replace('_', " ")
        )));
    }
    let by = project.review_actor();
    if data.answered_by() == Some(&by) {
        return Err(Error::Refused(format!("{reference} is yours already")));
    }
    take(project, &review, &by)
}

/// The open reviews no one listens to ([`unlistened`]) that `by` may take: not its own already, and none of whose
/// tasks another agent's live claim holds. By number.
///
/// # Errors
/// The reviews can't be read.
pub fn orphaned(project: &Project, by: &Actor) -> Result<Vec<ReviewModel>> {
    let now = project.now();
    let claims = crate::query::list_claims(project);
    Ok(unlistened(project)?
        .into_iter()
        .map(|(review, _)| review)
        .filter(|r| r.data().answered_by() != Some(by))
        .filter(|r| {
            !r.covers().iter().any(|key| {
                project.resolve_task(&key.to_string()).is_ok_and(|id| {
                    claims.iter().any(|c| {
                        c.task() == Some(&id) && c.holder(now).is_some_and(|holder| holder != by)
                    })
                })
            })
        })
        .collect())
}

/// `atm review adopt --orphaned` (ATM-1156): every open review no one listens to whose tasks no one else holds
/// ([`orphaned`]), taken over by whoever runs it. A review of an agent this machine doesn't know (on another clone,
/// perhaps) is left alone, and so is a person's. The reviews taken, by number; none is no error.
///
/// # Errors
/// A store error.
pub fn adopt_orphaned(project: &mut Project) -> Result<Vec<Adoption>> {
    let by = project.review_actor();
    let found = orphaned(project, &by)?;
    found.iter().map(|r| take(project, r, &by)).collect()
}

#[cfg(test)]
mod tests;
