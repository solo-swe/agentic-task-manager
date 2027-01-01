use atm_common::task::NoteText;
use atm_common::{ObjectId, TaskHandle, TaskId};

use atm_review::records;
use atm_review::rounds::RangeRound;

use crate::lifecycle::Event;
use crate::state::SkipResolution;

use super::{
    CodeReview, Error, Increment, Kind, LiveReview, Project, Result, ReviewHeader, ReviewRef,
    ReviewStore, Reviews, Status, StatusCommand, Verdict, Vocabulary, agent_at_work,
    agent_of_tasks, ask_review, change_task_status, key_of_id, link, resolve, resolve_all_but_gone,
    review_keys, store,
};

/// Open a review, link its tasks, and put them in review (one waiting on its reviewers; a draft or a live one leaves
/// them as they are). An agent's review waiting on its reviewers has every task checked first ([`openings`]): the
/// command either opens the review with all its tasks in review, or refuses and writes nothing (ATM-631). A task whose
/// own claim lapsed while the agent worked (the checks ran long) is started again first, and its note says so. A
/// person's review puts the tasks in progress in review and links the others as they are (a review of files for a
/// task an agent hasn't started yet).
///
/// # Errors
/// What the review's rules refuse (`atm_review::rules`), an unknown task, a task [`openings`] refuses, or a store
/// error.
pub fn create(
    project: &mut Project,
    mut review: CodeReview,
    first: &Increment,
) -> Result<ReviewHeader> {
    let ids = resolve(project, &review.covers)?;
    let taken_back = crate::lifecycle::check_open(project, review.data.status, &ids)?;
    for id in &taken_back {
        change_task_status(project, &StatusCommand::Start, id, None)?;
    }
    review.covers = ids.iter().map(|id| key_of_id(project, id)).collect();
    let mut reviews = store(project)?;
    let header = Reviews::new(&mut reviews).create(review, first)?;
    if let Some(maintenance) = project.store_maintenance() {
        let _ = maintenance.track_reviews();
    }
    link(project, &header, &ids, true)?;
    if header.status == Status::Waiting {
        let (back, rest): (Vec<TaskId>, Vec<TaskId>) =
            ids.into_iter().partition(|id| taken_back.contains(id));
        ask_review(project, &rest, &header, &header.title)?;
        let lapsed = format!(
            "{} (its claim had lapsed: taken back to open this review)",
            header.title
        );
        ask_review(project, &back, &header, &lapsed)?;
    }
    let opened = atm_review::wire::review(&store(project)?.review(&header.reference)?);
    keep_round(project, &opened, 1)?;
    Ok(header)
}

/// Open a live review (ADR-018 §4.7, ATM-1123): the working copy against its baseline, with no round and no task. One a
/// person opens is of an agent's work: the person reviews it, and the working copy is the agent's at work in it, else
/// nobody's yet.
///
/// # Errors
/// What the review's rules refuse, or a store error.
pub fn create_live(project: &mut Project, mut review: LiveReview) -> Result<ReviewHeader> {
    if let Some(opener) = review.data.author.clone()
        && !opener.is_agent()
    {
        if !review.data.reviewers.contains(&opener) {
            review.data.reviewers.push(opener);
        }
        review.data.author = agent_at_work(project);
    }
    let mut reviews = store(project)?;
    let header = Reviews::new(&mut reviews).create_live(review)?;
    if let Some(maintenance) = project.store_maintenance() {
        let _ = maintenance.track_reviews();
    }
    Ok(header)
}

/// A round added: its number, and what atm did to its range, when it did anything (ATM-725).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedRound {
    /// Its number.
    pub number: u32,
    /// Its range recorded from where the round before ended, saying so.
    pub recorded: Option<String>,
}

/// The author's next round (ATM-725): the review is open again, and its tasks in progress go back in review.
///
/// # Errors
/// What the review's rules refuse, or a store error.
pub fn add_round(
    project: &mut Project,
    reference: &ReviewRef,
    round: &Increment,
) -> Result<AddedRound> {
    round_added(project, reference, round, None)
}

/// The author's next round made of a commit range, as [`add_round`]: a commit round, so what it changed is from where
/// the round before ended, saying so when the range started elsewhere ([`atm_review::rounds::range_moved`]).
///
/// # Errors
/// As [`add_round`]'s.
pub fn add_range_round(
    project: &mut Project,
    reference: &ReviewRef,
    range: &RangeRound,
) -> Result<AddedRound> {
    round_added(project, reference, &range.round, Some(&range.base))
}

fn round_added(
    project: &mut Project,
    reference: &ReviewRef,
    round: &Increment,
    base: Option<&ObjectId>,
) -> Result<AddedRound> {
    let mut reviews = store(project)?;
    let outcome = crate::lifecycle::check(
        project,
        &reviews.review(reference)?,
        &Event::Round,
        &round.by,
    )?;
    let model = reviews.review(reference)?;
    let before = atm_review::wire::review(&model);
    let recorded = match (project.vcs(), &model) {
        (Some(vcs), super::ReviewModel::Code(code)) => {
            atm_review::rounds::range_moved(&vcs, code, round, base)
        }
        _ => None,
    };
    if let (Some(vcs), Some(head), None) = (
        project.vcs(),
        round.version.commit().map(|c| c.object().clone()),
        &round.submodule,
    ) {
        let owners = crate::review_pages::commit_owners(project);
        if let Some(rewrite) = super::rewrite_before_round(&before, &head, &*vcs, &owners)? {
            super::record_rewrite(&mut reviews, &rewrite)?;
        }
    }
    let number = Reviews::new(&mut reviews)
        .add_round(reference, round)?
        .round
        .content
        .number
        .get();
    let after = atm_review::wire::review(&reviews.review(reference)?);
    let header = after.header.clone();
    let added = AddedRound { number, recorded };
    if header.status == Status::Draft {
        keep_round(project, &after, number)?;
        return Ok(added);
    }
    for id in &outcome.take_back {
        change_task_status(project, &StatusCommand::Start, id, None)?;
    }
    for (id, moves) in &outcome.reopened {
        for change in moves {
            change_task_status(project, change, id, None)?;
        }
    }
    let (back, rest): (Vec<TaskId>, Vec<TaskId>) = outcome
        .named
        .into_iter()
        .partition(|id| outcome.take_back.contains(id));
    ask_review(project, &rest, &header, &format!("round {number}"))?;
    let lapsed = format!("round {number} (its claim had lapsed: taken back for this round)");
    ask_review(project, &back, &header, &lapsed)?;
    keep_round(project, &after, number)?;
    Ok(added)
}

fn keep_round(project: &Project, review: &atm_review::model::Review, number: u32) -> Result<()> {
    let (Some(vcs), Some(round)) = (
        project.vcs(),
        review.rounds.iter().find(|r| r.number == number),
    ) else {
        return Ok(());
    };
    atm_review::rounds::keep(&vcs, &review.header.reference, round).map_err(|e| {
        Error::failed(format!(
            "{} round {number} is recorded, but its commit isn't kept, so a deleted branch or garbage collection could drop it: {e}",
            review.header.reference
        ))
    })
}

/// The author changes the review's summary, its Description (with a round: `atm review round --summary-file`).
///
/// # Errors
/// What the review's rules refuse (an ended review, not its author), or a store error.
pub fn edit_summary(project: &mut Project, reference: &ReviewRef, summary: &str) -> Result<()> {
    let by = project.review_actor();
    let mut reviews = store(project)?;
    Reviews::new(&mut reviews).edit_summary(reference, summary, &by)
}

/// A live review's working copy compared with another revision (ATM-1123): `rev` resolved to its commit here (a branch
/// to the commit it is at now), kept as the review's baseline; the header it left.
///
/// # Errors
/// A revision that isn't a commit here, what the review's rules refuse (a review that isn't live, someone who may
/// not), or a store error.
pub fn set_baseline(
    project: &mut Project,
    reference: &ReviewRef,
    rev: &str,
) -> Result<ReviewHeader> {
    let baseline = crate::reviews::rounds::baseline(&crate::reviews::vcs(project)?, rev)?;
    let by = project.review_actor();
    let mut reviews = store(project)?;
    Reviews::new(&mut reviews).set_baseline(reference, &baseline, &by)?;
    Ok(atm_review::wire::header(&reviews.review(reference)?))
}

/// A reviewer submits (§3.11's *Submit*); approving or sending back is every named task's decision, recorded as the
/// reviewer: approved, or changes requested with a note linking the review (`atm loop next` then hands the task back).
/// A task not in review is left as it is. `overriding`: a person's explicit override of who may decide, with why,
/// recorded in the review (the rules' `submit`).
///
/// # Errors
/// What the review's rules refuse, or a store error.
pub fn submit(
    project: &mut Project,
    reference: &ReviewRef,
    verdict: Verdict,
    body: Option<&str>,
    overriding: Option<&str>,
) -> Result<()> {
    let by = project.review_actor();
    let mut reviews = store(project)?;
    let before = reviews.review(reference)?;
    let event = Event::Submit {
        verdict,
        overriding,
        also_open: &[],
    };
    let outcome = crate::lifecycle::check(project, &before, &event, &by)?;
    Reviews::new(&mut reviews).submit(reference, verdict, body, overriding, &by)?;
    let after = reviews.review(reference)?;
    for (id, command) in outcome.tasks {
        let change = crate::lifecycle::review_decision(&after, command)?;
        change_task_status(project, &change, &id, None)?;
    }
    Ok(())
}

pub(crate) fn check_decision(
    project: &Project,
    ids: &[TaskId],
    change: &StatusCommand,
) -> Result<()> {
    let data = project.data();
    let vocab: &Vocabulary = &data.vocabulary()?;
    let stamp = project.now();
    let runtime = project.runtime();
    for id in ids {
        let Some(task) = data.task(id)? else {
            return Err(Error::NotFound(format!("no task {id}")));
        };
        if task.kind(vocab) != Some(Kind::Review) {
            continue;
        }
        let held = data.dependencies_of(std::slice::from_ref(&task))?;
        let tasks: Vec<&atm_common::Task> = held.iter().collect();
        let mut copy = task.clone();
        crate::state::change_status(
            &mut copy,
            change,
            None,
            vocab,
            &tasks,
            project.actor(),
            stamp,
            &|id| crate::query::archived_task(&data, id),
            &|other| crate::foreign::status(runtime, other),
        )
        .map_err(|e| {
            Error::failed(format!(
                "the decision can't reach {}, so it isn't recorded: {e}",
                project.task_key(&task)
            ))
        })?;
    }
    Ok(())
}

/// End a review without approval; with `reject`, its tasks in review are rejected too (only when the user says so,
/// §3.8).
///
/// # Errors
/// What the review's rules refuse, or a store error.
pub fn close(
    project: &mut Project,
    reference: &ReviewRef,
    reason: &str,
    reject: bool,
) -> Result<()> {
    let by = project.review_actor();
    let mut reviews = store(project)?;
    let before = reviews.review(reference)?;
    let outcome = crate::lifecycle::check(project, &before, &Event::Close { reject }, &by)?;
    let rejection = if outcome.tasks.is_empty() {
        None
    } else {
        Some(crate::lifecycle::closing_rejection(&before, Some(reason))?)
    };
    Reviews::new(&mut reviews).close(reference, reason, &by)?;
    if let Some(rejection) = rejection {
        for (id, _) in outcome.tasks {
            change_task_status(project, &rejection, &id, None)?;
        }
    }
    Ok(())
}

/// A person skips a review's tasks in review, saying why (ATM-1111, the page's *Skip task*): each in one step, as a
/// person's `atm task state <key> skipped` does, which closes the review with them, saying so
/// ([`follow_task_decision`]).
///
/// # Errors
/// An agent skipping, a review that can't be closed now, no task in review, no reason, a task the skip can't reach
/// (nothing is written then), or a store error.
pub fn skip_tasks(project: &mut Project, reference: &ReviewRef, reason: &str) -> Result<()> {
    let by = project.review_actor();
    let before = store(project)?.review(reference)?;
    let outcome = crate::lifecycle::check(project, &before, &Event::Skip, &by)?;
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::Invalid("the reason is empty".into()));
    }
    let skip = StatusCommand::Skip {
        resolution: SkipResolution::WontDo,
        reason: Some(NoteText::try_from(reason.to_owned())?),
    };
    for (id, _) in outcome.tasks {
        crate::changes::change_task_status(project, &skip, &id, None)?;
    }
    Ok(())
}

/// A person reopens an approved or closed review with no round (ATM-1111, `atm review reopen`): it is waiting again,
/// its approval no longer counting, the reason on its record, and each of its tasks that left review goes back in
/// review, its note naming the review and the reason.
///
/// # Errors
/// An agent reopening, a review not ended, no reason, a task that can't go back in review (nothing is written then),
/// or a store error.
pub fn reopen(project: &mut Project, reference: &ReviewRef, reason: &str) -> Result<()> {
    let by = project.review_actor();
    let mut reviews = store(project)?;
    let before = reviews.review(reference)?;
    let outcome = crate::lifecycle::check(project, &before, &Event::Reopen, &by)?;
    let note = NoteText::try_from(format!(
        "{} reopened: {}",
        before.identity().reference,
        reason.trim()
    ))?;
    Reviews::new(&mut reviews).reopen(reference, reason, &by)?;
    for (id, moves) in outcome.reopened {
        for change in moves {
            let change = match change {
                StatusCommand::Reopen { .. } => StatusCommand::Reopen {
                    reason: Some(note.clone()),
                },
                StatusCommand::Review { .. } => StatusCommand::Review {
                    note: Some(note.clone()),
                },
                other => other,
            };
            change_task_status(project, &change, &id, None)?;
        }
    }
    Ok(())
}

pub(crate) fn follow_task_decision(
    project: &mut Project,
    id: &TaskId,
    change: &StatusCommand,
) -> Result<()> {
    if project.by_agent() {
        return Ok(());
    }
    let (status, what) = match change.command() {
        crate::state::Command::Done => (
            Status::Approved,
            "was done outside the review: approved with it",
        ),
        crate::state::Command::Skip => (Status::Closed, "was skipped: closed with it"),
        crate::state::Command::Reject => (Status::Closed, "was rejected: closed with it"),
        _ => return Ok(()),
    };
    let waiting = super::awaited_reviews(project, id)?;
    if waiting.is_empty() {
        return Ok(());
    }
    let by = project.review_actor();
    let key = key_of_id(project, id);
    let why = change
        .reason()
        .map_or_else(String::new, |r| format!(" ({})", r.as_str()));
    let mut reviews = store(project)?;
    for reference in waiting {
        let review = reviews.review(&reference)?;
        let body = format!("Its task {key} {what}{why}.");
        records::record(&mut *reviews, &review, &body, &by)?;
        records::change_data(&mut *reviews, &review, |data| data.status = status)?;
    }
    Ok(())
}

/// Name more tasks, or fewer (§3.2 ③): added ones are linked (and, for an open review, those in progress go in
/// review); removed ones are unlinked, with a note saying so.
///
/// # Errors
/// What the review's rules refuse, an unknown task, or a store error.
pub fn set_tasks(
    project: &mut Project,
    reference: &ReviewRef,
    add: &[TaskHandle],
    remove: &[TaskHandle],
) -> Result<ReviewHeader> {
    let by = project.review_actor();
    let mut reviews = store(project)?;
    let before = reviews.review(reference)?;
    let (added, removed) = (
        resolve(project, add)?,
        resolve_all_but_gone(project, &before, remove)?,
    );
    let taken_back = crate::lifecycle::check_set_tasks(project, &before, &added, &by)?;
    let mut tasks: Vec<TaskHandle> = before
        .covers()
        .iter()
        .filter(|t| {
            !remove.contains(t)
                && review_keys::task_of(project, Some(&*reviews), &before, t)
                    .ok()
                    .is_none_or(|id| !removed.contains(&id))
        })
        .cloned()
        .collect();
    for id in &added {
        let key = key_of_id(project, id);
        if !tasks.contains(&key) {
            tasks.push(key);
        }
    }
    Reviews::new(&mut reviews).set_tasks(reference, tasks, &by)?;
    let data = before.data();
    if data.author.is_none()
        && let Some(agent) = agent_of_tasks(project, &added)
        && !data.reviewers.contains(&agent)
    {
        let named = reviews.review(reference)?;
        records::change_data(&mut *reviews, &named, |data| data.author = Some(agent))?;
    }
    let header = atm_review::wire::header(&reviews.review(reference)?);
    for id in &taken_back {
        change_task_status(project, &StatusCommand::Start, id, None)?;
    }
    link(project, &header, &added, true)?;
    link(project, &header, &removed, false)?;
    let unlinked = format!("No longer reviewed in {}", header.reference);
    for id in &removed {
        crate::changes::add_task_note(project, id, &unlinked)?;
    }
    if header.status == Status::Waiting {
        ask_review(project, &added, &header, &header.title)?;
    }
    Ok(header)
}

#[cfg(test)]
mod tests;
