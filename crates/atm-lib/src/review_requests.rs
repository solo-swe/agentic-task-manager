//! What the app and the browser ask of a project's reviews (docs/code-review-design.md §3.12, ATM-572): one function
//! per operation, each the same atm-lib call and review rules as its `atm review …` command, acting as the project's
//! actor, which the front ends open **as the user** (`Member::project_as_user`), never as an agent. A review's
//! decisions stay the user's (I23): these are the user's own actions in their page.
//!
//! The request bodies are [`bodies`]', checked as the CLI checks its arguments: texts not empty and at most
//! [`MAX_TEXT`] characters, revisions only as commits (atm-vcs).

mod bodies;

pub(crate) use bodies::checked_text;
pub use bodies::{
    ChangeToReview, CommentUpdate, Decision, DecisionKind, FirstLiveComment, MAX_TEXT, NewComment,
    NewPoke, NewReply, ReviewBaseline, ReviewClosing, ReviewOpening, ReviewReopening, ReviewStart,
    ReviewTasks, RulesOverride, request_from,
};

use atm_common::{Error, ObjectId, Result, TaskHandle};

use crate::project::Project;
use crate::reviews::{
    self, Actor, Anchor, CommentId, NewLiveReview, NewReview, NewRound, ReviewHeader, ReviewRef,
    ReviewStore, Reviews, Status, Verdict, rounds,
};

/// The first round of a review of `change`, made by `by`, and the commit its work starts from when it is a commit
/// round: a range (`BASE..`, its head `HEAD`), or the working copy's changes against `base` (else `HEAD`).
fn first_round(
    project: &Project,
    change: &ChangeToReview,
    by: &Actor,
) -> Result<(NewRound, Option<ObjectId>)> {
    let vcs = reviews::vcs(project)?;
    if let Some(range) = &change.range {
        let (base, head) = range
            .split_once("..")
            .ok_or_else(|| Error::Invalid(format!("a range is BASE..HEAD, not {range}")))?;
        let range =
            rounds::from_range(&vcs, base, if head.is_empty() { "HEAD" } else { head }, by)?;
        return Ok((range.round, Some(range.base)));
    }
    if change.uncommitted {
        let base = change.base.as_deref().unwrap_or("HEAD");
        return Ok((rounds::from_working(&vcs, base, by)?, None));
    }
    Err(Error::Invalid(
        "say what to review: a range or the uncommitted changes".into(),
    ))
}

/// A new review (`atm review create`, or `live`), its tasks in progress put in review when it is open.
///
/// # Errors
/// No change named, one git can't diff, an empty title, or what the review's rules refuse.
pub fn open_review(project: &mut Project, opening: ReviewOpening) -> Result<ReviewHeader> {
    let status = match opening.start {
        ReviewStart::Draft => Status::Draft,
        ReviewStart::Open => Status::Waiting,
        ReviewStart::Live => return open_live_review(project, opening),
    };
    let by = project.review_actor();
    let (first, baseline) = first_round(project, &opening.change, &by)?;
    reviews::create(
        project,
        NewReview {
            title: checked_text("the title", &opening.title)?.to_string(),
            summary: opening.summary,
            tasks: reviews::task_handles(&opening.tasks)?,
            author: Some(by),
            reviewers: opening.reviewers.into_iter().map(Actor::from).collect(),
            baseline,
            status,
            first,
        },
    )
}

/// A new live review: the working copy against its baseline (`base`, else `HEAD`), with no round and no task
/// (ADR-018 §4.7, ATM-1123).
///
/// # Errors
/// A task named, a base that isn't a commit here, an empty title, or what the review's rules refuse.
fn open_live_review(project: &mut Project, opening: ReviewOpening) -> Result<ReviewHeader> {
    if !opening.tasks.is_empty() {
        return Err(Error::Invalid(
            "a live review names no task: it is of the working copy as it is".into(),
        ));
    }
    let base = opening.change.base.as_deref().unwrap_or("HEAD");
    let baseline = rounds::baseline(&reviews::vcs(project)?, base)?;
    reviews::create_live(
        project,
        NewLiveReview {
            title: checked_text("the title", &opening.title)?.to_string(),
            author: Some(project.review_actor()),
            reviewers: opening.reviewers.into_iter().map(Actor::from).collect(),
            baseline,
        },
    )
}

/// A new chain on `review` (`atm review comment`): its first comment's ID.
///
/// # Errors
/// No such review, an empty text, or what the review's rules refuse.
pub fn add_comment(
    project: &Project,
    review: &ReviewRef,
    comment: NewComment,
) -> Result<CommentId> {
    let mut store = reviews::store(project)?;
    let model = store.review(review)?;
    let found = atm_review::wire::review(&model);
    let body = checked_text("the comment", &comment.body)?;
    let mut anchor = Anchor {
        // On the round it was written on, the latest when none is named; a live review has none, whatever its page
        // numbered its working copy (ATM-1123)
        round: if reviews::is_live_review(&model) {
            None
        } else {
            Some(
                comment
                    .round
                    .unwrap_or_else(|| model.rounds().last().map_or(1, |r| r.content.number.get())),
            )
        },
        path: comment.path,
        side: comment.side,
        lines: comment.lines,
        quote: comment.quote,
        origin: None,
    };
    // Where it is found again (ATM-1130, ADR-018 §4.7): its first line's blame origin, on a round; on a live review's
    // working copy, that or the line's text
    if let Some(vcs) = project.vcs() {
        reviews::check_anchor(&model, &anchor)?;
        anchor = if anchor.round.is_none() {
            reviews::on_working_copy(&found, anchor, &*vcs)?
        } else {
            let origin = reviews::blame_origin(&found, &anchor, &*vcs)?;
            Anchor { origin, ..anchor }
        };
    }
    Reviews::new(&mut store)
        .comment(
            &found.header.reference,
            &anchor,
            body,
            &project.review_actor(),
        )
        .map(|added| added.comment)
}

/// An unsaved live view's first comment (ATM-628): it saves the view as a live review against `base` (else `HEAD`),
/// titled [`crate::review_pages::LIVE_TITLE`], and is its first chain. The comment is checked on the unsaved view
/// first, so a refused one saves nothing. The review saved, and the comment's ID.
///
/// # Errors
/// The project isn't in git, `base` isn't a commit here, an empty text, an anchor the working copy hasn't, or what the
/// review's rules refuse.
pub fn save_live_review(
    project: &mut Project,
    first: &FirstLiveComment,
) -> Result<(ReviewHeader, CommentId)> {
    let base = first.base.as_deref();
    let comment = first.comment();
    checked_text("the comment", &comment.body)?;
    let unsaved = crate::review_pages::unsaved_live_review(project, base)?;
    let anchor = Anchor {
        round: None,
        path: comment.path.clone(),
        side: comment.side,
        lines: comment.lines,
        quote: comment.quote.clone(),
        origin: None,
    };
    reviews::check_anchor(&unsaved, &anchor)?;
    let served = atm_review::wire::review(&unsaved);
    if let Some(vcs) = project.vcs() {
        reviews::on_working_copy(&served, anchor, &*vcs)?;
    }
    let baseline = served
        .header
        .baseline
        .ok_or_else(|| Error::failed("an unsaved live view always has its baseline"))?;
    let header = reviews::create_live(
        project,
        NewLiveReview {
            title: crate::review_pages::LIVE_TITLE.into(),
            author: Some(project.review_actor()),
            reviewers: Vec::new(),
            baseline,
        },
    )?;
    let id = add_comment(project, &header.reference, comment)?;
    Ok((header, id))
}

/// A poke on `review` (`atm review poke`, ATM-611): a nudge its agent hears through its review watch and answers,
/// with an optional message; the poke's ID. A person pokes; an agent answers pokes, never makes one.
///
/// # Errors
/// No such review, an agent poking, a message over [`MAX_TEXT`], or what the review's rules refuse (an ended
/// review).
pub fn poke_review(project: &Project, review: &ReviewRef, poke: &NewPoke) -> Result<CommentId> {
    let by = project.review_actor();
    if by.is_agent() {
        return Err(Error::Invalid(
            "a person pokes a review: an agent answers a poke (atm review reply), never makes one"
                .into(),
        ));
    }
    let body = poke.body.as_deref().map_or("", str::trim);
    if !body.is_empty() {
        checked_text("the poke's message", body)?;
    }
    let mut store = reviews::store(project)?;
    Reviews::new(&mut store)
        .poke(review, body, &by)
        .map(|poked| poked.comment)
}

/// A reply to `comment` (`atm review reply`): the reply's ID.
///
/// # Errors
/// No such review or comment, an empty text.
pub fn reply_to_comment(
    project: &Project,
    review: &ReviewRef,
    comment: &CommentId,
    reply: &NewReply,
) -> Result<CommentId> {
    let mut store = reviews::store(project)?;
    Reviews::new(&mut store)
        .reply(
            review,
            comment,
            checked_text("the reply", &reply.body)?,
            &project.review_actor(),
        )
        .map(|replied| replied.comment)
}

/// A comment's text changed (one's own, `atm review edit`) or its resolved box (`atm review resolve`).
///
/// # Errors
/// Neither or both asked for, no such comment, or what the review's rules refuse (another's text, a reply's box).
pub fn update_comment(
    project: &Project,
    review: &ReviewRef,
    comment: &CommentId,
    update: CommentUpdate,
) -> Result<()> {
    let mut store = reviews::store(project)?;
    let by = project.review_actor();
    match (update.body, update.resolved) {
        (Some(body), None) => Reviews::new(&mut store)
            .edit(review, comment, checked_text("the comment", &body)?, &by)
            .map(|_| ()),
        (None, Some(resolved)) => Reviews::new(&mut store)
            .resolve(review, comment, resolved, &by)
            .map(|_| ()),
        _ => Err(Error::Invalid(
            "change the comment's body or its resolved box, one of them".into(),
        )),
    }
}

/// A reviewer's decision (`atm review submit`), which becomes the review's tasks', sent with the person's drafts on the
/// review (ATM-612): every check first, then the drafts, then the decision. A comment with no words of its own and
/// drafts to send only sends them (the page's *Publish comments*), which anyone may.
///
/// # Errors
/// A comment with neither its text nor drafts, what the review's rules refuse (the author deciding, an ended review),
/// or a draft atm refused: the others are sent, it is kept with its reason, and the decision isn't sent.
pub fn submit_decision(
    project: &mut Project,
    review: &ReviewRef,
    decision: &Decision,
) -> Result<ReviewHeader> {
    let verdict = match decision.decision {
        DecisionKind::Approve => Verdict::Approve,
        DecisionKind::RequestChanges => Verdict::RequestChanges,
        DecisionKind::Comment => Verdict::Comment,
    };
    let body = decision
        .body
        .as_deref()
        .map(|b| checked_text("the comment", b))
        .transpose()?;
    let overriding = decision
        .override_rules
        .as_ref()
        .map(|o| checked_text("the reason for the override", &o.reason))
        .transpose()?;
    // A person's drafts go with it; an agent has none (it comments at once)
    let by = project.review_actor();
    let pending = if by.is_agent() {
        Vec::new()
    } else {
        crate::review_drafts::list_drafts(project, review)?
            .into_iter()
            .filter(|d| !d.unfinished)
            .collect()
    };
    let publish_only = verdict == Verdict::Comment && body.is_none();
    if publish_only && pending.is_empty() {
        return Err(Error::Invalid(
            "a comment on the review needs its text, or drafts to send".into(),
        ));
    }
    if !publish_only {
        // Taken, with the drafts open by then, before any is sent (ATM-1135)
        let also_open: Vec<String> = pending
            .iter()
            .filter(|d| d.is_top_level())
            .map(|d| format!("{} (your draft)", d.id))
            .collect();
        Reviews::new(&mut reviews::store(project)?)
            .check_submit(review, verdict, overriding, &by, &also_open)?;
    }
    if !pending.is_empty() {
        // Every draft atm takes is sent; one it refuses stays a draft with its reason (ATM-1127). The decision then
        // waits: it never goes out without the comments written for it
        let delivery = crate::review_drafts::send_drafts(project, review)?;
        if !delivery.kept.is_empty() {
            let held = if publish_only {
                String::new()
            } else {
                " Your decision wasn't sent: it goes once every draft is sent or removed."
                    .to_string()
            };
            return Err(Error::failed(format!("{}.{held}", delivery.kept_message())));
        }
    }
    if !publish_only {
        reviews::submit(project, review, verdict, body, overriding)?;
    }
    Ok(atm_review::wire::header(
        &reviews::store(project)?.review(review)?,
    ))
}

/// The review closed without approval (`atm review close`); with `skip_tasks`, a person's *Skip task* (ATM-1111): its
/// tasks in review skipped, which closes it with them.
///
/// # Errors
/// A status other than `closed`, an empty reason, both `reject_tasks` and `skip_tasks`, or what the review's rules
/// refuse.
pub fn close_review(
    project: &mut Project,
    review: &ReviewRef,
    closing: &ReviewClosing,
) -> Result<ReviewHeader> {
    if closing.status != Status::Closed {
        return Err(Error::Invalid(
            "a review is changed here only to closed".into(),
        ));
    }
    let reason = checked_text("the reason", &closing.reason)?;
    match (closing.reject_tasks, closing.skip_tasks) {
        (true, true) => {
            return Err(Error::Invalid(
                "a review's tasks are rejected or skipped, not both".into(),
            ));
        }
        (_, true) => reviews::skip_tasks(project, review, reason)?,
        (reject, false) => reviews::close(project, review, reason, reject)?,
    }
    Ok(atm_review::wire::header(
        &reviews::store(project)?.review(review)?,
    ))
}

/// An approved or closed review opened again (`atm review reopen`, ATM-1111): it waits on its reviewers, its tasks
/// back in review, the reason a note on each and on the review.
///
/// # Errors
/// An empty reason, or what the review's rules refuse (a review that hasn't ended, an agent).
pub fn reopen_review(
    project: &mut Project,
    review: &ReviewRef,
    reopening: &ReviewReopening,
) -> Result<ReviewHeader> {
    reviews::reopen(
        project,
        review,
        checked_text("the reason", &reopening.reason)?,
    )?;
    Ok(atm_review::wire::header(
        &reviews::store(project)?.review(review)?,
    ))
}

/// The tasks it reviews, as a whole (`atm review tasks`, with what to add and remove worked out).
///
/// # Errors
/// No such review or task, or what the review's rules refuse.
pub fn set_review_tasks(
    project: &mut Project,
    review: &ReviewRef,
    wanted: &ReviewTasks,
) -> Result<ReviewHeader> {
    let wanted = reviews::task_handles(&wanted.tasks)?;
    let now = reviews::store(project)?.review(review)?.covers().to_vec();
    let add: Vec<TaskHandle> = wanted
        .iter()
        .filter(|t| !now.contains(t))
        .cloned()
        .collect();
    let remove: Vec<TaskHandle> = now
        .iter()
        .filter(|t| !wanted.contains(t))
        .cloned()
        .collect();
    reviews::set_tasks(project, review, &add, &remove)
}

/// The revision a live review's working copy is compared with (ATM-1123): `atm review baseline`, the page's picker.
///
/// # Errors
/// No such review, an empty revision or one that isn't a commit here, or what the review's rules refuse.
pub fn set_review_baseline(
    project: &mut Project,
    review: &ReviewRef,
    wanted: &ReviewBaseline,
) -> Result<ReviewHeader> {
    let rev = checked_text("the baseline", &wanted.baseline)?.trim();
    reviews::set_baseline(project, review, rev)
}

#[cfg(test)]
mod tests;
