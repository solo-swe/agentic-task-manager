//! The review table (ATM-633, docs/task-review-state-machine.md §3.4, §5.4): what each event does to a review, or why
//! it may not, pure, for the commands to check before they write and a front end to ask (§5.2's `can`).

use atm_common::{Error, Result};

use super::{Verdict, answers, decides, is_author, not_now, refused};
use crate::code_review::{ReviewData, ReviewModel};
use crate::model::{Actor, Status};

/// What happens to a review, the events whose rules are the review's own (ATM-633, docs/task-review-state-machine.md
/// §3.4, §5.4). The task table and their composition are atm-lib's (`lifecycle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewEvent<'a> {
    /// A draft goes to its reviewers.
    AskForReview,
    /// The author's next round: on an ended review, it reopens it (ATM-1111).
    Round,
    /// A reviewer's decision, or a comment on the whole; `overriding` a person's override of who decides, with why;
    /// `also_open` comments open by then besides the review's own (a reviewer's drafts sent with it, ATM-612).
    Submit {
        verdict: Verdict,
        overriding: Option<&'a str>,
        also_open: &'a [String],
    },
    /// Ended without approval.
    Close,
    /// An approved or closed review waiting on its reviewers again, with no round (ATM-1111): who may is atm-lib's (a
    /// person).
    Reopen,
    /// The tasks it names changed.
    SetTasks,
    /// Its summary changed.
    EditSummary,
    /// A live review's working copy compared with another commit (ATM-1123).
    SetBaseline,
}

/// What an event does to a review, once its rules let it: its next status (none: it stays), the author it takes (a
/// round's maker, on a live review a person opened), and the override a decision was made under.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Transition<'a> {
    pub status: Option<Status>,
    pub author: Option<Actor>,
    pub overridden: Option<&'a str>,
}

/// The review table (ATM-633): what `event` by `by` does to `review`, or why it may not, the refusal's words and kind
/// (its exit code) as each command has always said them. Pure: it reads the review given and writes nothing, so a
/// front end can ask it what a reader may do (§5.2's `can`) as the commands do before writing.
///
/// # Errors
/// The refusal: an ended review, someone who may not, a status the event isn't for, an approval with comments open, an
/// override without its reason.
pub fn review_next<'a>(
    review: &ReviewModel,
    event: &ReviewEvent<'a>,
    by: &Actor,
) -> Result<Transition<'a>> {
    let header = review.data();
    let reference = &review.identity().reference;
    let status = header.status;
    let ended = |what: &str| -> Result<()> {
        if status.ended() {
            Err(not_now(review, what))
        } else {
            Ok(())
        }
    };
    let stays = Transition::default();
    let to = |status: Status| Transition {
        status: Some(status),
        ..Transition::default()
    };
    // Who answers the review (ATM-1155): its worker once its task was taken, else its author
    let whose = whose(header);
    let author_or_decider = |what: String| -> Result<()> {
        if answers(header, by) || decides(header, by) {
            Ok(())
        } else {
            Err(refused(what))
        }
    };
    match *event {
        ReviewEvent::AskForReview => {
            if status != Status::Draft {
                return Err(not_now(review, "be asked for again"));
            }
            if !answers(header, by) {
                return Err(refused(format!(
                    "only {reference}'s {whose} asks for its review"
                )));
            }
            Ok(to(Status::Waiting))
        }
        ReviewEvent::Round => round_next(review, by),
        ReviewEvent::Submit {
            verdict,
            overriding,
            also_open,
        } => {
            ended("be submitted on")?;
            submit_next(review, verdict, overriding, also_open, by)
        }
        ReviewEvent::Reopen => {
            if !status.ended() {
                return Err(not_now(
                    review,
                    "be reopened (only an approved or closed review is)",
                ));
            }
            Ok(to(Status::Waiting))
        }
        ReviewEvent::Close => {
            ended("be closed")?;
            author_or_decider(format!(
                "{reference} is closed by its {whose} or a reviewer"
            ))?;
            Ok(to(Status::Closed))
        }
        ReviewEvent::SetTasks => {
            ended("change its tasks")?;
            author_or_decider(format!(
                "{reference}'s tasks are changed by its {whose} or a reviewer"
            ))?;
            Ok(stays)
        }
        ReviewEvent::EditSummary => {
            ended("change its summary")?;
            if !answers(header, by) {
                return Err(refused(format!(
                    "{reference}'s summary is its {whose}'s to change"
                )));
            }
            Ok(stays)
        }
        ReviewEvent::SetBaseline => {
            if status != Status::Live {
                return Err(not_now(
                    review,
                    "change its baseline (only a live review has one)",
                ));
            }
            author_or_decider(format!(
                "{reference}'s baseline is changed by its {whose} or a reviewer"
            ))?;
            Ok(stays)
        }
    }
}

/// Who answers `header`'s review, as its refusals name them: its worker once its task was taken (ATM-1155), else its
/// author.
fn whose(header: &ReviewData) -> &'static str {
    if header.worker.is_some() {
        "worker"
    } else {
        "author"
    }
}

/// A round: its worker's, else its author's (ATM-1155; one not known yet takes the round's maker, unless a reviewer),
/// so a review outlives the session that opened it; a review sent back or ended
/// (approved or closed: reopened, ATM-1111) is waiting on its reviewers again. A live review has none: it is the working
/// copy as it is, commented on and closed (ATM-1123).
pub(super) fn round_next<'a>(review: &ReviewModel, by: &Actor) -> Result<Transition<'a>> {
    let header = review.data();
    let reference = &review.identity().reference;
    if header.status == Status::Live {
        return Err(not_now(
            review,
            "have a round (a live review is the working copy as it is, commented on and closed)",
        ));
    }
    let author = match header.answered_by() {
        Some(answerer) if answerer != by => {
            return Err(refused(format!(
                "only {reference}'s {} adds its rounds",
                whose(header)
            )));
        }
        None if header.reviewers.contains(by) => {
            return Err(refused(format!(
                "{reference}'s rounds are its author's, not a reviewer's"
            )));
        }
        None => Some(by.clone()),
        Some(_) => None,
    };
    let next = matches!(
        header.status,
        Status::ChangesRequested | Status::Approved | Status::Closed
    )
    .then_some(Status::Waiting);
    Ok(Transition {
        status: next,
        author,
        ..Transition::default()
    })
}

/// A submission on a review that isn't ended: who decides (or a person's override, with why), then what the verdict
/// leads to. An approval needs every top-level comment resolved, `also_open` counted as open (ATM-1135): an override
/// lifts who may decide, never that.
pub(super) fn submit_next<'a>(
    review: &ReviewModel,
    verdict: Verdict,
    overriding: Option<&'a str>,
    also_open: &[String],
    by: &Actor,
) -> Result<Transition<'a>> {
    let header = review.data();
    let reference = &review.identity().reference;
    let status = header.status;
    let overridden = match overriding {
        Some(reason) if reason.trim().is_empty() => {
            return Err(Error::Invalid(
                "overriding the review's rules needs the reason why".into(),
            ));
        }
        // One who may decide anyway: nothing to override
        _ if decides(header, by) => None,
        Some(reason) => Some(reason),
        None => {
            return Err(refused(format!(
                "{} is decided by its reviewers{}; a person may override that, saying why",
                reference,
                if header.reviewers.is_empty() {
                    ", not its author"
                } else {
                    ""
                }
            )));
        }
    };
    let next = match verdict {
        // Sent back too (ATM-609): a reviewer may change their mind, or settle what they asked for themselves
        Verdict::Approve => {
            // A live review has no task for an approval to reach: it is commented on and closed (ATM-1123)
            if status == Status::Live {
                return Err(not_now(
                    review,
                    "be approved (a live review is commented on and closed, never approved)",
                ));
            }
            if !status.in_play() {
                return Err(not_now(review, "be approved"));
            }
            let open: Vec<String> = review
                .open_comments()
                .map(|c| c.content.id.0.clone())
                .chain(also_open.iter().cloned())
                .collect();
            if !open.is_empty() {
                return Err(Error::failed(format!(
                    "{} can't be approved while comments are open: {}",
                    reference,
                    open.join(", ")
                )));
            }
            Some(Status::Approved)
        }
        // Sent back already, it isn't sent back again (CR-2): a reviewer's further words are a comment, which the page
        // calls *Publish comments*
        Verdict::RequestChanges => {
            if status != Status::Waiting {
                return Err(not_now(review, "be sent back"));
            }
            Some(Status::ChangesRequested)
        }
        Verdict::Comment => None,
    };
    Ok(Transition {
        status: next,
        overridden,
        ..Transition::default()
    })
}

/// Why `who` may not decide `header`'s review, said in the record of an override.
pub(super) fn not_a_decider(header: &ReviewData, who: &Actor) -> &'static str {
    if is_author(header, who) {
        "its author"
    } else {
        "not one of its reviewers"
    }
}
