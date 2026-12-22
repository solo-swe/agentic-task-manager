//! A reviewer's drafts (ATM-612, from CR-2): comments and replies written for a review and sent together, with its
//! decision or on their own, as GitHub's *start a review*. Until then they are the reviewer's alone: kept by the
//! runtime's [`DraftStore`] (in the user's state folder), never in the review's folder, which is committed to git, so
//! no one else sees them and an agent's review watch hears nothing of them. A list per project, review and person.
//!
//! A draft on a file is anchored as a comment is, on its round, so the page places it on later rounds as it places
//! that round's comments; on a live review, one about what is there now is anchored when it is sent, as a comment made
//! then would be (`add_comment`). A person drafts; an agent comments at once.

use atm_common::review_draft::{Draft, DraftId, Place, Refusal};
use atm_common::{Error, Result};
use atm_db::{DraftKey, DraftStore};
use atm_review::code_review::ReviewModel;
use serde::Deserialize;

use crate::project::Project;
use crate::review_requests::{self, NewComment, NewReply};
use crate::reviews::{self, CommentId, ReviewRef, ReviewStore, Side};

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
fn opened(project: &Project, review: &ReviewRef) -> Result<(ReviewModel, DraftKey)> {
    let person = drafter(project)?;
    let found = reviews::store(project)?.review(review)?;
    let key = DraftKey {
        project: project.root().map(std::path::Path::to_path_buf),
        review: found.identity().id.clone(),
        person,
    };
    Ok((found, key))
}

fn drafts(project: &Project) -> &dyn DraftStore {
    project.runtime().draft_store()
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
/// round it hasn't, or drafts that can't be kept. An ended review takes drafts, as it takes comments (ATM-1111).
pub fn add_draft(project: &Project, review: &ReviewRef, new: NewDraft) -> Result<Draft> {
    let (found, key) = opened(project, review)?;
    let body = review_requests::checked_text("the draft", &new.body)?.to_string();
    let place = if let Some(to) = new.reply_to {
        if new.path.is_some() || new.lines.is_some() || new.quote.is_some() || new.round.is_some() {
            return Err(Error::Invalid(
                "a reply is placed by the comment it answers: give no file, lines, quote or round"
                    .into(),
            ));
        }
        if found.published_comment(&to).is_none() {
            return Err(Error::NotFound(format!(
                "{} has no comment {to}",
                found.identity().reference
            )));
        }
        Place::Reply { to }
    } else {
        let last = found.rounds().last().map_or(1, |r| r.content.number.get());
        // On the round it was written on (the latest when none is named), so it stays with that round's lines; on a
        // live review, which has none, what is there now is anchored when it is sent (ATM-1123)
        let round = if reviews::is_live_review(&found) {
            None
        } else {
            let round = new.round.unwrap_or(last);
            if !found
                .rounds()
                .iter()
                .any(|r| r.content.number.get() == round)
            {
                return Err(Error::Invalid(format!(
                    "{} has no round {round}",
                    found.identity().reference
                )));
            }
            // Checked now as sending will check it, so a draft atm won't take is refused while it is being written
            // (ATM-1127), never found out at Submit: the review's rule, then its commit's file and lines (ATM-1130)
            let anchor = reviews::Anchor {
                round: Some(round),
                path: new.path.clone(),
                side: new.side,
                lines: new.lines,
                quote: new.quote.clone(),
                origin: None,
            };
            reviews::check_anchor(&found, &anchor)?;
            if let Some(vcs) = project.vcs() {
                reviews::blame_origin(&atm_review::wire::review(&found), &anchor, &*vcs)?;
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
        // Changed, it is tried afresh at the next send
        draft.refusal = None;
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

fn no_draft(review: &ReviewModel, id: &DraftId) -> Error {
    Error::NotFound(format!(
        "you have no draft {id} on {}",
        review.identity().reference
    ))
}

/// A draft sending didn't send, and why: it stays a draft, its refusal kept on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptDraft {
    pub id: DraftId,
    pub refusal: Refusal,
}

/// What sending a person's drafts came to (ATM-1127): the comments and replies made, in the order written, and the
/// drafts atm refused, kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftDelivery {
    pub sent: Vec<CommentId>,
    pub kept: Vec<KeptDraft>,
}

impl DraftDelivery {
    /// What it says when a draft was kept: how many were sent, and each kept one with its reason.
    #[must_use]
    pub fn kept_message(&self) -> String {
        let reasons: Vec<String> = self
            .kept
            .iter()
            .map(|k| format!("{}: {}", k.id, k.refusal))
            .collect();
        format!(
            "{} sent, {} kept as drafts, each with its reason: {}",
            self.sent.len(),
            self.kept.len(),
            reasons.join("; ")
        )
    }
}

/// Every draft of the user's on `review` sent, in the order written, each as the comment or reply it is. Each is sent
/// in a change of its own, and gone from the drafts in it, so two sends at once never send a draft twice. One atm
/// refuses (its comment gone, a file it won't take) stays a draft with its refusal on it, and the rest are still sent
/// (ATM-1127): one refusal never holds back the others. An unfinished one (ATM-883) stays, unsent: its box is still
/// being written.
///
/// # Errors
/// Drafts that can't be read or kept. A draft atm refuses is no error: it is in the delivery's `kept`.
pub fn send_drafts(project: &Project, review: &ReviewRef) -> Result<DraftDelivery> {
    let (_, key) = opened(project, review)?;
    let mut delivery = DraftDelivery::default();
    let mut tried: Vec<DraftId> = Vec::new();
    loop {
        let mut more = false;
        drafts(project).update(&key, &mut |kept| {
            let Some(at) = kept
                .drafts
                .iter()
                .position(|d| !d.unfinished && !tried.contains(&d.id))
            else {
                return Ok(());
            };
            more = true;
            let draft = kept.drafts[at].clone();
            tried.push(draft.id.clone());
            match send(project, review, draft.place, draft.body) {
                Ok(id) => {
                    kept.drafts.remove(at);
                    delivery.sent.push(id);
                }
                Err(e) => {
                    let refusal = Refusal(e.to_string());
                    kept.drafts[at].refusal = Some(refusal.clone());
                    delivery.kept.push(KeptDraft {
                        id: draft.id,
                        refusal,
                    });
                }
            }
            Ok(())
        })?;
        if !more {
            return Ok(delivery);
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
