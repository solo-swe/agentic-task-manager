//! A reviewer's drafts (ATM-612, ATM-1175): their comments and replies in the review store in the Draft state, shown to
//! them alone until they publish them, with their decision or on their own. A person drafts; an agent comments at once.

use atm_common::review_draft::{Draft, Place};
use atm_common::{Actor, Error, Result};
use atm_review::code_review::{CommentState, ReviewModel};
use serde::Deserialize;

use crate::project::Project;
use crate::review_requests::{self, NewComment};
use crate::reviews::{self, CommentId, ReviewRef, ReviewStore, Reviews, Side};

/// `POST …/reviews/<CR>/drafts`: a draft comment, as a new comment is given (its file, lines, side, quote and round),
/// or a draft reply, with `reply_to`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(deny_unknown_fields)]
pub struct NewDraft {
    /// The comment it answers: a reply, then, and nothing of a place
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub reply_to: Option<CommentId>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub path: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub lines: Option<(u32, u32)>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub side: Side,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub quote: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub round: Option<u32>,
    pub body: String,
}

/// `PATCH …/reviews/<CR>/drafts/<c>`: a draft's text.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(deny_unknown_fields)]
pub struct DraftUpdate {
    pub body: String,
}

/// Who drafts: the project's actor, a person.
fn drafter(project: &Project) -> Result<Actor> {
    let me = project.review_actor();
    if me.is_agent() {
        return Err(Error::Invalid(
            "a person drafts a review's comments: an agent comments at once (atm review comment)"
                .into(),
        ));
    }
    Ok(me)
}

/// `by`'s drafts in `review`, in the order written.
fn drafts_of(review: &ReviewModel, by: &Actor) -> Vec<Draft> {
    let live = reviews::is_live_review(review);
    review
        .chains()
        .iter()
        .flat_map(|chain| {
            chain.comments().filter_map(move |comment| {
                let content = &comment.content;
                if content.state != CommentState::Draft || &content.author != by {
                    return None;
                }
                let place = if content.id == chain.first.content.id {
                    let anchor = atm_review::wire::anchor(chain, live);
                    Place::Comment {
                        path: anchor.path,
                        lines: anchor.lines,
                        side: anchor.side,
                        quote: anchor.quote,
                        round: anchor.round,
                    }
                } else {
                    Place::Reply {
                        to: chain.first.content.id.clone(),
                    }
                };
                Some(Draft {
                    id: content.id.clone(),
                    at: comment.at,
                    body: content.body.as_str().to_owned(),
                    place,
                })
            })
        })
        .collect()
}

/// The user's drafts on `review`, in the order written (`atm review drafts`).
///
/// # Errors
/// An agent asking, or no such review.
pub fn list_drafts(project: &Project, review: &ReviewRef) -> Result<Vec<Draft>> {
    let me = drafter(project)?;
    let found = reviews::store(project)?.review(review)?;
    Ok(drafts_of(&found, &me))
}

/// A new draft of the user's on `review` (`atm review draft`): placed as a comment made now would be.
///
/// # Errors
/// An agent drafting, an empty text, a reply with a place of its own, or what the review's rules refuse.
pub fn add_draft(project: &Project, review: &ReviewRef, new: NewDraft) -> Result<Draft> {
    let me = drafter(project)?;
    let body = review_requests::checked_text("the draft", &new.body)?;
    let mut store = reviews::store(project)?;
    let added = if let Some(to) = new.reply_to {
        if new.path.is_some() || new.lines.is_some() || new.quote.is_some() || new.round.is_some() {
            return Err(Error::Invalid(
                "a reply is placed by the comment it answers: give no file, lines, quote or round"
                    .into(),
            ));
        }
        Reviews::new(&mut store).draft_reply(review, &to, body, &me)?
    } else {
        let model = store.review(review)?;
        let anchor = review_requests::anchored(
            project,
            &model,
            NewComment {
                path: new.path,
                lines: new.lines,
                side: new.side,
                quote: new.quote,
                round: new.round,
                body: body.to_owned(),
            },
        )?;
        Reviews::new(&mut store).draft_comment(&model.identity().reference, &anchor, body, &me)?
    };
    drafts_of(&store.review(review)?, &me)
        .into_iter()
        .find(|d| d.id == added.comment)
        .ok_or_else(|| Error::failed("the draft wasn't kept"))
}

/// A draft's text changed (`atm review draft --edit`).
///
/// # Errors
/// An agent asking, no such draft of theirs, an empty text, or the store's.
pub fn update_draft(
    project: &Project,
    review: &ReviewRef,
    id: &CommentId,
    update: &DraftUpdate,
) -> Result<Draft> {
    let me = drafter(project)?;
    let body = review_requests::checked_text("the draft", &update.body)?;
    let mut store = reviews::store(project)?;
    let found = store.review(review)?;
    if !drafts_of(&found, &me).iter().any(|d| &d.id == id) {
        return Err(no_draft(&found, id));
    }
    Reviews::new(&mut store).edit(review, id, body, &me)?;
    drafts_of(&store.review(review)?, &me)
        .into_iter()
        .find(|d| &d.id == id)
        .ok_or_else(|| no_draft(&found, id))
}

/// A draft thrown away (`atm review draft --remove`).
///
/// # Errors
/// An agent asking, no such draft of theirs, or the store's.
pub fn remove_draft(project: &Project, review: &ReviewRef, id: &CommentId) -> Result<()> {
    let me = drafter(project)?;
    let mut store = reviews::store(project)?;
    Reviews::new(&mut store)
        .remove_draft(review, id, &me)
        .map(|_| ())
}

fn no_draft(review: &ReviewModel, id: &CommentId) -> Error {
    Error::NotFound(format!(
        "you have no draft {id} on {}",
        review.identity().reference
    ))
}

/// Every draft of the user's on `review` published, in the order written: the comments and replies they became.
///
/// # Errors
/// An agent asking, no such review, or the store's: the drafts published before it stay published.
pub fn send_drafts(project: &Project, review: &ReviewRef) -> Result<Vec<CommentId>> {
    let me = drafter(project)?;
    let mut store = reviews::store(project)?;
    let pending = drafts_of(&store.review(review)?, &me);
    let mut rules = Reviews::new(&mut store);
    pending
        .into_iter()
        .map(|draft| rules.publish(review, &draft.id, &me).map(|_| draft.id))
        .collect()
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
