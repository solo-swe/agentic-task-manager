//! The review commands: open, round, summary, submit, close, the tasks named.

use atm_common::task::NoteText;
use atm_common::{ObjectId, TaskHandle, TaskId};

use atm_review::rounds::RangeRound;

use crate::lifecycle::Event;
use crate::state::SkipResolution;

use super::{
    Error, Kind, NewLiveReview, NewReview, NewRound, Project, Result, ReviewFilter, ReviewHeader,
    ReviewRef, ReviewStore, Reviews, Status, StatusCommand, Verdict, Vocabulary, agent_at_work,
    agent_of_tasks, ask_review, change_task_status, key_of_id, link, names_task, resolve,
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
pub fn create(project: &mut Project, mut new: NewReview) -> Result<ReviewHeader> {
    let ids = resolve(project, &new.tasks)?;
    // An agent opening a review of its work: every task checked first, through the machine (ATM-631, ATM-712). A
    // person may open one of files for a task not started yet, for an agent to answer when it takes the task (the
    // sandbox's red-team review): it is linked, as it is
    let taken_back = crate::lifecycle::check_open(project, new.status, &ids)?;
    for id in &taken_back {
        change_task_status(project, &StatusCommand::Start, id, None)?;
    }
    // The review names its tasks by key, without the `~` of a provisional one (ATM-594): a reference atm resolves
    new.tasks = ids.iter().map(|id| key_of_id(project, id)).collect();
    let mut reviews = store(project)?;
    let header = Reviews::new(&mut reviews).create(new)?;
    // The first review: its files merge by atm on branches too (staged with the review's folder, by whoever commits)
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
    let opened = store(project)?.get_review(&header.reference)?;
    keep_round(project, &opened, 1)?;
    Ok(header)
}

/// Open a live review (ADR-018 §4.7, ATM-1123): the working copy against its baseline, with no round and no task. One a
/// person opens is of an agent's work: the person reviews it, and the working copy is the agent's at work in it, else
/// nobody's yet.
///
/// # Errors
/// What the review's rules refuse, or a store error.
pub fn create_live(project: &mut Project, mut new: NewLiveReview) -> Result<ReviewHeader> {
    if let Some(opener) = new.author.clone()
        && !opener.is_agent()
    {
        if !new.reviewers.contains(&opener) {
            new.reviewers.push(opener);
        }
        new.author = agent_at_work(project);
    }
    let mut reviews = store(project)?;
    let header = Reviews::new(&mut reviews).create_live(new)?;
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

/// The author's next round, recorded as its increment (ATM-725, [`atm_review::rounds::as_increment`]): the review is
/// open again, and its tasks in progress go back in review.
///
/// # Errors
/// What the review's rules refuse, or a store error.
pub fn add_round(
    project: &mut Project,
    reference: &ReviewRef,
    round: NewRound,
) -> Result<AddedRound> {
    round_added(project, reference, round, None)
}

/// The author's next round made of a commit range, as [`add_round`]: recorded from where the round before ended, and
/// saying so when the range started elsewhere.
///
/// # Errors
/// As [`add_round`]'s.
pub fn add_range_round(
    project: &mut Project,
    reference: &ReviewRef,
    range: RangeRound,
) -> Result<AddedRound> {
    round_added(project, reference, range.round, Some(&range.base))
}

/// [`add_round`], `base` where the range the round was made of starts.
fn round_added(
    project: &mut Project,
    reference: &ReviewRef,
    round: NewRound,
    base: Option<&ObjectId>,
) -> Result<AddedRound> {
    let mut reviews = store(project)?;
    // Checked whole first (ATM-633, ATM-594): a round is never kept without its tasks going back in review
    let before = reviews.get_review(reference)?;
    let outcome = crate::lifecycle::check(project, &before, &Event::Round, &round.by)?;
    // Its note is the author's, whatever atm records its range as (ATM-1115)
    let note = round.note.clone();
    let (mut round, recorded) = match project.vcs() {
        Some(vcs) => atm_review::rounds::as_increment(&vcs, &before, round, base),
        None => (round, None),
    };
    round.note = note;
    // History rewritten since the round before (a rebase, an amend): recorded first, its chains moved to the new
    // commits (ADR-018 §4.6, C10, ATM-1131). The project's history only: a submodule's round is in its own repository
    if let (Some(vcs), Some(head), None) = (
        project.vcs(),
        round
            .kind
            .end_commit()
            .and_then(|c| ObjectId::parse(c).ok()),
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
        .number;
    let after = reviews.get_review(reference)?;
    let header = after.header.clone();
    let added = AddedRound { number, recorded };
    // A draft waits on no one yet: its tasks stay as they are (ATM-713)
    if header.status == Status::Draft {
        keep_round(project, &after, number)?;
        return Ok(added);
    }
    // The author's own task its lapse sent back to to do, started again first (the design's hole 1); its review note
    // says so, as opening a review does
    for id in &outcome.take_back {
        change_task_status(project, &StatusCommand::Start, id, None)?;
    }
    // A round on an ended review takes back its tasks decided in review first (ATM-1111): the round asks again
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

/// Round `number` of `review` kept in the project's version control (ADR-018 §7, [`atm_review::rounds::keep`]), last,
/// once the review and its tasks are as the command leaves them: a keep refused leaves nothing half done, only the
/// round's commit not kept, as the error says. With no version control, nothing to keep.
///
/// # Errors
/// The keep refused.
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
    Ok(reviews.get_review(reference)?.header)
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
    // Checked whole first (ATM-633): the review's rules, and every task the decision changes, found (ATM-594) and
    // able to move (ATM-670): all or none
    let before = reviews.get_review(reference)?;
    let event = Event::Submit {
        verdict,
        overriding,
        also_open: &[],
    };
    let outcome = crate::lifecycle::check(project, &before, &event, &by)?;
    Reviews::new(&mut reviews).submit(reference, verdict, body, overriding, &by)?;
    let after = reviews.get_review(reference)?;
    for (id, command) in outcome.tasks {
        let change = crate::lifecycle::review_decision(&after, command)?;
        change_task_status(project, &change, &id, None)?;
    }
    Ok(())
}

/// Whether `change` may change each of `ids` in review, checked through the state machine on a copy before anything
/// is written (ATM-670, audit R7): a decision was recorded on the review, then the second task's change failed, and
/// the two were left split. A task not in review is left as it is, as [`submit`] does.
///
/// # Errors
/// The first task the state machine refuses, naming it.
pub(crate) fn check_decision(
    project: &Project,
    ids: &[TaskId],
    change: &StatusCommand,
) -> Result<()> {
    let vocab: &Vocabulary = project.store().vocabulary()?;
    let tasks = project.store().list_tasks()?;
    let stamp = project.now();
    let runtime = project.runtime();
    for id in ids {
        let Some(task) = project.store().get_task(id)? else {
            return Err(Error::NotFound(format!("no task {id}")));
        };
        if task.kind(vocab) != Some(Kind::Review) {
            continue;
        }
        let mut copy = task.clone();
        crate::state::change_status(
            &mut copy,
            change,
            None,
            vocab,
            &tasks,
            project.actor(),
            stamp,
            &|id| crate::query::archived_task(project.store(), id),
            &|other| crate::foreign::status(runtime, other),
        )
        .map_err(|e| {
            Error::failed(format!(
                "the decision can't reach {}, so it isn't recorded: {e}",
                project.task_key(task)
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
    // Checked whole first (ATM-633): with `reject`, every task it rejects found and able to move, before it closes
    let before = reviews.get_review(reference)?;
    let outcome = crate::lifecycle::check(project, &before, &Event::Close { reject }, &by)?;
    // The rejection its tasks get, worded before the review closes: a reason too long for their note refuses it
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
    let before = store(project)?.get_review(reference)?;
    let outcome = crate::lifecycle::check(project, &before, &Event::Skip, &by)?;
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::Invalid("the reason is empty".into()));
    }
    let skip = StatusCommand::Skip {
        resolution: SkipResolution::WontDo,
        reason: Some(NoteText::try_from(reason.to_owned())?),
    };
    // The person's own skip, as `atm task state` makes it: its rules, and the review following it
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
    let before = reviews.get_review(reference)?;
    let outcome = crate::lifecycle::check(project, &before, &Event::Reopen, &by)?;
    let note = NoteText::try_from(format!(
        "{} reopened: {}",
        before.header.reference,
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

/// A review follows its task's decision (ATM-1111): a person's done, skip or rejection of a task outside its review
/// ends each review still waiting on it the same way, with a resolved note saying why: done approves it, a skip or a
/// rejection closes it. A review already decided is left as it is (its own decision moved the task). An agent's move
/// ends none: an agent never decides a review (I23).
///
/// # Errors
/// A store error.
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
        let review = reviews.get_review(&reference)?;
        let anchor = crate::reviews::on_the_review(&review);
        let body = format!("Its task {key} {what}{why}.");
        let comment = reviews
            .add_comment(&review.header.id, anchor, &body, &by)?
            .comment;
        reviews.resolve(&review.header.id, &comment, true)?;
        reviews.set_status(&review.header.id, status, &by)?;
    }
    Ok(())
}

/// Taking a task takes its open reviews (ATM-1155, docs/review-ownership-design.md §2.2): the agent that starts it
/// answers them from then on (adds their rounds, hears their comments), so a review outlives the session that opened
/// it. A person's start takes none: an agent goes on answering until a person adopts the review. The reviews taken.
///
/// # Errors
/// A store error.
pub(crate) fn take_reviews(project: &Project, id: &TaskId) -> Result<Vec<ReviewRef>> {
    if !project.by_agent() {
        return Ok(Vec::new());
    }
    let by = project.review_actor();
    let key = key_of_id(project, id);
    let mut reviews = store(project)?;
    let mut taken = Vec::new();
    for header in reviews.list_reviews(&ReviewFilter::default())? {
        let open = !header.status.ended() && header.status != Status::Live;
        if !open
            || header.answerer() == Some(&by)
            || !names_task(project, Some(&*reviews), &header, &key)
        {
            continue;
        }
        reviews.set_worker(&header.id, &by)?;
        taken.push(header.reference);
    }
    Ok(taken)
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
    let before = reviews.get_review(reference)?;
    let header = before.header.clone();
    let (added, removed) = (resolve(project, add)?, resolve(project, remove)?);
    // Checked whole first (ATM-712): the review's rules, then each added task as a new review checks its tasks
    // (ATM-631), so it is never named beside a task that can't follow it
    let taken_back = crate::lifecycle::check_set_tasks(project, &before, &added, &by)?;
    // A key stays unless the task the review meant by it is removed (ATM-630: an old key may mean the task that moved)
    let mut tasks: Vec<TaskHandle> = header
        .tasks
        .iter()
        .filter(|t| {
            !remove.contains(t)
                && review_keys::task_of(project, Some(&*reviews), &header, t)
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
    // A review nobody's change yet becomes the agent's whose task it now names
    if header.author.is_none()
        && let Some(agent) = agent_of_tasks(project, &added)
        && !header.reviewers.contains(&agent)
    {
        reviews.set_author(&header.id, &agent)?;
    }
    let header = reviews.get_review(reference)?.header;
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
