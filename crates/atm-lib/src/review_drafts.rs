//! A reviewer's drafts (ATM-612, from CR-2): comments and replies written for a review and sent together, with its
//! decision or on their own, as GitHub's *start a review*. Until then they are the reviewer's alone: kept by the
//! runtime's [`DraftStore`] (in the user's state folder), never in the review's folder, which is committed to git, so
//! no one else sees them and an agent's review watch hears nothing of them. A list per project, review and person.
//!
//! A draft on a file is anchored as a comment is, on its round, so the page places it on later rounds as it places
//! that round's comments; on a live review, one about what is there now is anchored when it is sent, as a comment made
//! then would be (`add_comment`). A person drafts; an agent comments at once.

use atm_common::review_draft::{Draft, DraftId, Place};
use atm_common::{Error, Result};
use atm_db::{DraftKey, DraftStore};
use serde::Deserialize;

use crate::project::Project;
use crate::review_requests::{self, NewComment, NewReply};
use crate::reviews::{self, CommentId, ReviewRef, ReviewStore, Side, Status};

/// `POST …/reviews/<CR>/drafts`: a draft comment, as a new comment is given (its file, lines, side, quote and round),
/// or a draft reply, with `reply_to`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NewDraft {
    /// The comment it answers: a reply, then, and nothing of a place
    #[serde(default)]
    pub reply_to: Option<CommentId>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub lines: Option<(u32, u32)>,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub quote: Option<String>,
    #[serde(default)]
    pub round: Option<u32>,
    pub body: String,
    /// What a box held as it was being written, kept as it is typed (ATM-883), so leaving the page never loses it: not
    /// sent with a decision, counted or shown as a draft; the page opens its box again with it
    #[serde(default)]
    pub unfinished: bool,
}

/// `PATCH …/reviews/<CR>/drafts/<d>`: a draft's text.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DraftUpdate {
    pub body: String,
}

/// Who drafts: the project's actor, a person.
fn drafter(project: &Project) -> Result<String> {
    let me = project.review_actor();
    if me.is_agent() {
        return Err(Error::Invalid(
            "a person drafts a review's comments: an agent comments at once (atm review comment)"
                .into(),
        ));
    }
    Ok(me.to_string())
}

/// The review, and the key of the user's drafts on it.
fn opened(project: &Project, review: &ReviewRef) -> Result<(reviews::Review, DraftKey)> {
    let person = drafter(project)?;
    let found = reviews::store(project)?.get_review(review)?;
    let key = DraftKey {
        project: project.root().map(std::path::Path::to_path_buf),
        review: found.header.id.clone(),
        person,
    };
    Ok((found, key))
}

fn drafts(project: &Project) -> &dyn DraftStore {
    project.runtime().draft_store()
}

fn not_ended(review: &reviews::Review, what: &str) -> Result<()> {
    if review.header.status.ended() {
        return Err(Error::Invalid(format!(
            "{} is {}: it can't {what}",
            review.header.reference,
            review.header.status.name()
        )));
    }
    Ok(())
}

/// The user's drafts on `review`, the oldest first (`atm review drafts`).
///
/// # Errors
/// An agent asking, no such review, or drafts that can't be read.
pub fn list_drafts(project: &Project, review: &ReviewRef) -> Result<Vec<Draft>> {
    let (_, key) = opened(project, review)?;
    Ok(drafts(project).drafts(&key)?.drafts)
}

/// A new draft of the user's on `review` (`atm review draft`).
///
/// # Errors
/// An agent drafting, an empty text, a reply with a place of its own, a comment it answers that the review hasn't, a
/// round it hasn't, an ended review, or drafts that can't be kept.
pub fn add_draft(project: &Project, review: &ReviewRef, new: NewDraft) -> Result<Draft> {
    let (found, key) = opened(project, review)?;
    not_ended(&found, "take drafts")?;
    let body = review_requests::checked_text("the draft", &new.body)?.to_string();
    let place = if let Some(to) = new.reply_to {
        if new.path.is_some() || new.lines.is_some() || new.quote.is_some() || new.round.is_some() {
            return Err(Error::Invalid(
                "a reply is placed by the comment it answers: give no file, lines, quote or round"
                    .into(),
            ));
        }
        if !found.comments().any(|c| c.id == to) {
            return Err(Error::NotFound(format!(
                "{} has no comment {to}",
                found.header.reference
            )));
        }
        Place::Reply { to }
    } else {
        let last = found.rounds.last().map_or(1, |r| r.number);
        // On the round it was written on (the latest when none is named), so it stays with that round's lines; on a
        // live review, what is there now is anchored when it is sent
        let now = new.round.is_none_or(|r| r > last);
        let round = if found.header.status == Status::Live && now {
            None
        } else {
            let round = new.round.unwrap_or(last);
            if !found.rounds.iter().any(|r| r.number == round) {
                return Err(Error::Invalid(format!(
                    "{} has no round {round}",
                    found.header.reference
                )));
            }
            Some(round)
        };
        Place::Comment {
            path: new.path,
            lines: new.lines,
            side: new.side,
            quote: new.quote,
            round,
        }
    };
    let mut added = Err(Error::failed("the draft wasn't kept"));
    drafts(project).update(&key, &mut |kept| {
        added = Ok(kept.push(project.now(), body.clone(), place.clone(), new.unfinished));
        Ok(())
    })?;
    added
}

/// A draft's text changed (`atm review draft --edit`).
///
/// # Errors
/// An agent asking, no such review or draft, an empty text, or drafts that can't be kept.
pub fn update_draft(
    project: &Project,
    review: &ReviewRef,
    id: &DraftId,
    update: &DraftUpdate,
) -> Result<Draft> {
    let (found, key) = opened(project, review)?;
    let body = review_requests::checked_text("the draft", &update.body)?.to_string();
    let mut changed = Err(no_draft(&found, id));
    drafts(project).update(&key, &mut |kept| {
        let draft = kept
            .drafts
            .iter_mut()
            .find(|d| d.id == *id)
            .ok_or_else(|| no_draft(&found, id))?;
        draft.body.clone_from(&body);
        draft.at = project.now();
        changed = Ok(draft.clone());
        Ok(())
    })?;
    changed
}

/// A draft thrown away (`atm review draft --remove`).
///
/// # Errors
/// An agent asking, no such review or draft, or drafts that can't be kept.
pub fn remove_draft(project: &Project, review: &ReviewRef, id: &DraftId) -> Result<()> {
    let (found, key) = opened(project, review)?;
    drafts(project).update(&key, &mut |kept| {
        let before = kept.drafts.len();
        kept.drafts.retain(|d| d.id != *id);
        if kept.drafts.len() == before {
            return Err(no_draft(&found, id));
        }
        Ok(())
    })
}

fn no_draft(review: &reviews::Review, id: &DraftId) -> Error {
    Error::NotFound(format!(
        "you have no draft {id} on {}",
        review.header.reference
    ))
}

/// Every draft of the user's on `review` sent, in the order written, each as the comment or reply it is: their IDs.
/// Each is sent in a change of its own, and gone from the drafts in it, so two sends at once never send a draft twice,
/// and one that can't be sent (its comment gone, a refusal) leaves it and those after it to send again, the error
/// naming it. An unfinished one (ATM-883) stays, unsent: its box is still being written.
///
/// # Errors
/// What sending a comment or a reply refuses, naming the draft, or drafts that can't be kept.
pub fn send_drafts(project: &Project, review: &ReviewRef) -> Result<Vec<CommentId>> {
    let (_, key) = opened(project, review)?;
    let mut sent = Vec::new();
    loop {
        let mut this = None;
        drafts(project).update(&key, &mut |kept| {
            let Some(at) = kept.drafts.iter().position(|d| !d.unfinished) else {
                return Ok(());
            };
            let draft = kept.drafts[at].clone();
            let id = send(project, review, draft.place, draft.body).map_err(|e| {
                Error::failed(format!(
                    "your draft {} wasn't sent ({} sent before it): {e}",
                    draft.id,
                    sent.len()
                ))
            })?;
            kept.drafts.remove(at);
            this = Some(id);
            Ok(())
        })?;
        match this {
            Some(id) => sent.push(id),
            None => return Ok(sent),
        }
    }
}

/// A draft sent as the comment or reply it is: its ID.
fn send(project: &Project, review: &ReviewRef, place: Place, body: String) -> Result<CommentId> {
    match place {
        Place::Comment {
            path,
            lines,
            side,
            quote,
            round,
        } => review_requests::add_comment(
            project,
            review,
            NewComment {
                path,
                lines,
                side,
                quote,
                round,
                body,
            },
        ),
        Place::Reply { to } => {
            review_requests::reply_to_comment(project, review, &to, &NewReply { body })
        }
    }
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
