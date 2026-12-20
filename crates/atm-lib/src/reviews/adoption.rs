//! Taking a review over (ATM-1155, ATM-1156, docs/review-ownership-design.md §2.2): its taker becomes its worker,
//! answering it from then on (its rounds, its comments), so a review outlives the session that opened it. A take is
//! recorded on the review (whom from, when) and as a note on each of its tasks; the one it was taken from is told by
//! its watch, or at its next command; the taker's watch starts the review where theirs was. Taking never refuses for a
//! worker that still listens (ADR-017 §4: inform, never refuse): it says so.

use serde::Serialize;

use atm_common::TaskId;

use super::{
    Actor, Error, Project, Result, ReviewFilter, ReviewHeader, ReviewRef, Status, key_of_id,
    names_task, store,
};

/// Whom a review was taken from, as the taker is told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "actor", rename_all = "snake_case")]
pub enum FormerWorker {
    /// No one answered it: no author was known.
    NoOne,
    /// Its worker or author, with no watch running: told at its next command.
    Away(Actor),
    /// Its worker or author, whose watch runs: told at once.
    Listening(Actor),
}

/// A review taken over, and whom from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Adoption {
    pub review: ReviewRef,
    pub from: FormerWorker,
}

/// Whether `header`'s review is open to answer: neither ended nor live (a live review follows the working copy it was
/// opened on).
fn answerable(header: &ReviewHeader) -> bool {
    !header.status.ended() && header.status != Status::Live
}

/// `by` takes `header`'s review over, now.
fn take(project: &mut Project, header: &ReviewHeader, by: &Actor) -> Result<Adoption> {
    let take = header.taken_by(by, project.now());
    let from = match &take.from {
        None => FormerWorker::NoOne,
        Some(former) if crate::review_listen::listens(project, former) => {
            FormerWorker::Listening(former.clone())
        }
        Some(former) => FormerWorker::Away(former.clone()),
    };
    store(project)?.take_over(&header.id, &take)?;
    if let Some(former) = &take.from {
        crate::review_listen::carry_cursor(project, header, former, by)?;
    }
    let note = match &take.from {
        Some(former) => format!("{} taken over by {by} from {former}", header.reference),
        None => format!("{} taken over by {by}", header.reference),
    };
    // On its tasks in the task list; one archived or gone keeps no note
    for key in &header.tasks {
        let Ok(id) = project.resolve_task(&key.to_string()) else {
            continue;
        };
        if project.store().get_task(&id)?.is_some() {
            crate::changes::add_task_note(project, &id, &note)?;
        }
    }
    Ok(Adoption {
        review: header.reference.clone(),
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
    let named: Vec<ReviewHeader> = reviews
        .list_reviews(&ReviewFilter::default())?
        .into_iter()
        .filter(|h| answerable(h) && h.answerer() != Some(&by))
        .filter(|h| names_task(project, Some(&*reviews), h, &key))
        .collect();
    drop(reviews);
    named.iter().map(|h| take(project, h, &by)).collect()
}

/// `atm review adopt CR-7` (ATM-1156): whoever runs it takes the review over, a person too, whether or not its
/// worker still listens.
///
/// # Errors
/// No such review; refused for a live or ended review, or one its runner answers already.
pub fn adopt(project: &mut Project, reference: &ReviewRef) -> Result<Adoption> {
    let header = store(project)?.get_review(reference)?.header;
    if header.status == Status::Live {
        return Err(Error::Refused(format!(
            "{reference} is a live review: it follows the working copy it was opened on, and no one takes it over"
        )));
    }
    if header.status.ended() {
        return Err(Error::Refused(format!(
            "{reference} is {}: an ended review has nothing left to answer",
            header.status.name().replace('_', " ")
        )));
    }
    let by = project.review_actor();
    if header.answerer() == Some(&by) {
        return Err(Error::Refused(format!("{reference} is yours already")));
    }
    take(project, &header, &by)
}

/// `atm review adopt --orphaned` (ATM-1156): every open review no one listens to (its worker's or author's watch isn't
/// running, or it has none) whose tasks no one else holds a claim on, taken over by whoever runs it. The reviews
/// taken, by number; none is no error.
///
/// # Errors
/// A store error.
pub fn adopt_orphaned(project: &mut Project) -> Result<Vec<Adoption>> {
    let by = project.review_actor();
    let now = project.now();
    let claims = crate::query::list_claims(project);
    let mut orphaned: Vec<ReviewHeader> = store(project)?
        .list_reviews(&ReviewFilter::default())?
        .into_iter()
        .filter(|h| answerable(h) && h.answerer() != Some(&by))
        .filter(|h| {
            h.answerer()
                .is_none_or(|a| !crate::review_listen::listens(project, a))
        })
        .collect();
    orphaned.retain(|h| {
        !h.tasks.iter().any(|key| {
            project.resolve_task(&key.to_string()).is_ok_and(|id| {
                claims.iter().any(|c| {
                    c.task() == Some(&id) && c.holder(now).is_some_and(|holder| *holder != by)
                })
            })
        })
    });
    orphaned.sort_by_key(|h| h.number);
    orphaned.iter().map(|h| take(project, h, &by)).collect()
}

#[cfg(test)]
mod tests;
