//! Code reviews and tasks (docs/code-review-design.md §3.1's link, §3.8, ATM-565): the one place the two meet. A
//! review names its tasks (by key), each task links its reviews (`code_reviews`, by UUID and reference), and a
//! reviewer's decision on a review is every named task's review decision, recorded as the reviewer (I23: the user's,
//! never an agent's). A review's approval still counts for its task until a commit lands on it that the review didn't
//! see (ATM-1112); a live review is never approved (ATM-1123).
//!
//! The front ends call these, never `atm-review`'s store directly, so the tasks always follow.

use atm_common::{Error, Kind, Result, TASK_DIR, Task, Vocabulary};

pub use atm_review::files::comments_md;
pub use atm_review::rounds;
pub use atm_review::store::ReviewEntry;
pub use atm_review::{
    Side,
    model::{FileStatus, Round},
};

pub use atm_review::rules::{Verdict, check_anchor, is_live_review, on_the_review};
pub use atm_review::{
    Actor, Anchor, Chain, Comment, CommentFilter, CommentId, Patch, Review, ReviewFilter,
    ReviewHeader, ReviewId, ReviewRef, ReviewStore, Reviews, RoundKind, Status,
};
// A new review and its rounds, as the model has them (ATM-1177), for the front ends (ADR-003 §4)
pub use atm_review::code_review::{
    CodeReview, CodeVersion, CommitCodeVersion, DiffCodeVersion, Increment, LiveReview, Markdown,
};
pub use atm_review::records::{baseline_at, new_code_review, new_live_review, review_data};

// The reviews' own moves: each as a review asks it, so not refused as an agent's review without one (ATM-770)
use crate::changes::move_task_status as change_task_status;
use crate::project::Project;
use crate::review_keys;
use crate::state::StatusCommand;

/// Where the project's reviews are kept: its review store ([`Project::review_store`]), which keeps them in ADR-018's
/// model ([`served`] gives one as atm serves it).
///
/// # Errors
/// None since every project has its review store (ATM-929): the callers' `?` goes with ATM-925's audit.
pub fn store(project: &Project) -> Result<Box<dyn ReviewStore>> {
    Ok(Box::new(project.review_store()))
}

/// `review` as atm serves it (the REST routes, the app's commands, the CLI's JSON): in atm-common's shapes, with its
/// commit rounds' files derived from their commits in the project's version control (ADR-018 §7: they aren't stored);
/// none without version control.
#[must_use]
pub fn served(project: &Project, review: &ReviewModel) -> Review {
    let mut served = atm_review::wire::review(review);
    if let Some(vcs) = project.vcs() {
        rounds::with_commit_files(&vcs, &mut served);
    }
    served
}

/// `review` as atm lists it (the CLI's JSON, a review's line): its header in atm-common's shape, no comment or round.
#[must_use]
pub fn served_header(review: &ReviewModel) -> ReviewHeader {
    atm_review::wire::header(review)
}

/// The review `reference` names, as atm serves it ([`served`]).
///
/// # Errors
/// No such review, or it can't be read.
pub fn read(project: &Project, reference: &ReviewRef) -> Result<Review> {
    Ok(served(project, &store(project)?.review(reference)?))
}

pub use atm_review::code_review::ReviewModel;

/// Converts every review an older atm kept into this atm's format, once (`atm db migrate`, CR-520 c15): what was done
/// with each. Who resolved an older review's comment is read from the history, so a project without version control
/// has none of an older atm's reviews to convert.
///
/// # Errors
/// When its reviews can't be listed; one that can't be converted is [`ReviewConversion::Refused`], the others
/// converted all the same.
pub fn convert_older(project: &Project) -> Result<Vec<ReviewConversion>> {
    let Some(vcs) = project.vcs() else {
        return Ok(Vec::new());
    };
    let store = project.review_store();
    let mut held = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    held.convert_older(&vcs)
}

pub use atm_review::store::ReviewConversion;

mod adoption;
mod annotations;
mod approvals;
mod commands;
mod doctor;
mod linking;
mod live;
mod naming;
mod origins;
mod repo;

pub(crate) use adoption::take_reviews;
pub use adoption::{Adoption, adopt, adopt_orphaned, orphaned};
pub use annotations::{
    Annotations, EXCERPT_CHARS, LineAnnotations, LineComment, LineReview, LineTask,
    MOST_LINES_ANNOTATED, annotate_lines, annotate_whole_file, annotations, line_range, shown_file,
};
pub use approvals::*;
// What an annotation is asked of and answers, for the front ends (ADR-003 §4: they depend on atm-lib alone)
pub use atm_review::code_review::{
    ChainRef, CommitId, FileAnnotation, FileVersion, LineAnnotation, LineChain, LineChange,
    LineSummary, LineVersion, Owner, RoundNumber, RoundRef, ShownFile,
};
pub use atm_vcs::{LineNumber, LineOrigin, LineRange};
pub use commands::*;
pub use doctor::*;
pub(crate) use linking::{Opening, asked_into_review, kind_of, named, openings};
use linking::{agent_at_work, agent_of_tasks, ask_review, link, resolve};
pub use linking::{task_handle, task_handles};
pub use live::*;
pub use naming::*;
pub use origins::{
    RewriteApplication, blame_origin, on_working_copy, reanchor_live, record_rewrite,
};
mod rewritten;
pub use atm_review::RewriteRecording;
pub use atm_review::code_review::HistoryEdit;
pub use repo::*;
pub use rewritten::{HookRewrite, hook_pairs, record_hook_rewrite, rewrite_before_round};

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
