//! The one machine for tasks and their reviews (ATM-633, docs/task-review-state-machine.md §5): a review event is the
//! review table's (`atm_review::rules::review_next`) composed with the task table's (`state::change_status`), checked
//! whole before anything is written. [`check`] says what an event does, or the first refusal, and writes nothing;
//! the review commands (`reviews::{submit, close, add_round, …}`) call it first, then write in §5.3's order, and
//! [`can`] asks it of every action a reader could take, for the review page's buttons (§5.2).

use std::collections::BTreeMap;

use atm_common::task::{NoteKind, NoteText, ReviewState};
use atm_common::{Error, Kind, Result, TaskId};
use atm_review::code_review::ReviewModel;
use atm_review::rules::{ReviewEvent, review_next};

use crate::project::Project;
use crate::reviews::{self, Actor, Opening, ReviewRef, ReviewStore, Status, Verdict};
use crate::state::{Command, SkipResolution, StatusCommand};

/// What a review event asks for, as the commands ask it (ATM-633). The review's own events, and with them what they
/// do to its tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event<'a> {
    /// A reviewer's decision, or a comment on the whole; `overriding` a person's override of who decides, with why;
    /// `also_open` comments open by then besides the review's own (a reviewer's drafts sent with it, ATM-1135).
    Submit {
        verdict: Verdict,
        overriding: Option<&'a str>,
        also_open: &'a [String],
    },
    /// The author's next round: its tasks in progress go back in review. On an ended review it reopens it, unless the
    /// review was closed and a task of it skipped (a person reopens that one).
    Round,
    /// Ended without approval; with `reject`, its tasks in review are rejected.
    Close { reject: bool },
    /// An approved or closed review waiting again, with no round (ATM-1111), a person's: each task that left review
    /// goes back in review.
    Reopen,
    /// A person's skip of the review's tasks in review, in one step (ATM-1111, the page's *Skip task*): the review
    /// ends closed with them, as it may be closed.
    Skip,
}

/// What an event does, decided before anything is written: the review's next status (none: it stays) and each task
/// it moves, by the command the task table takes it through.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub review: Option<Status>,
    pub tasks: Vec<(TaskId, Command)>,
    /// Every task the review names, by ID, as it meant each (ATM-630): what a round puts back in review.
    pub named: Vec<TaskId>,
    /// The author's own tasks whose claim lapsed (ATM-632, the design's hole 1): started again before a round puts
    /// them back in review, so the round is never kept beside a task left in to do.
    pub take_back: Vec<TaskId>,
    /// What a reopening does to each task that left review (ATM-1111): the moves, in order, that put it back in review.
    pub reopened: Vec<(TaskId, Vec<StatusCommand>)>,
}

/// The moves that put a task back in review when a person reopens its review (ATM-1111), by where it is: done or
/// skipped, reopened and started again; approved in review, started again (an approval awaits its agent); rejected in
/// review, dropped and started again. In progress, to do or blocked, it is left as it is: its work goes on, and its
/// next round asks for the review.
fn back_in_review(project: &Project, id: &TaskId) -> Result<Vec<StatusCommand>> {
    let Some(task) = project.store().get_task(id)? else {
        return Ok(Vec::new());
    };
    let kind = reviews::kind_of(project, id)?.map(|(kind, _)| kind);
    let state = task.review_state();
    Ok(match kind {
        Some(Kind::Done | Kind::Skipped) => {
            vec![
                StatusCommand::Reopen { reason: None },
                StatusCommand::Start,
                REVIEW,
            ]
        }
        Some(Kind::Review) if state == Some(ReviewState::Rejected) => {
            vec![
                StatusCommand::Drop { handoff: None },
                StatusCommand::Start,
                REVIEW,
            ]
        }
        // Still waiting (its review closed without deciding it): it waits on the review reopened as it is
        Some(Kind::Review) if state.is_none_or(|s| s == ReviewState::Waiting) => Vec::new(),
        Some(Kind::Review) => vec![StatusCommand::Start, REVIEW],
        _ => Vec::new(),
    })
}

/// Whether each task's `moves`, in order, are allowed by the task table, tried on a copy (ATM-670, ATM-712): the
/// first refusal, worded by `refused` with the task's key; nothing is written.
fn check_moves(
    project: &Project,
    moves: &[(TaskId, Vec<StatusCommand>)],
    refused: &dyn Fn(&str, &Error) -> Error,
) -> Result<()> {
    if moves.is_empty() {
        return Ok(());
    }
    let vocab = project.store().vocabulary()?;
    let tasks = project.store().list_tasks()?;
    let stamp = project.now();
    let runtime = project.runtime();
    for (id, commands) in moves {
        let Some(task) = project.store().get_task(id)? else {
            return Err(Error::NotFound(format!("no task {id}")));
        };
        let mut copy = task.clone();
        for change in commands {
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
            .map_err(|e| refused(&project.task_key(task), &e))?;
        }
    }
    Ok(())
}

/// Whether `task`, in to do, is `agent`'s own work its lapse sent back (§3.3): its latest note is the lapse's ("lease
/// expired (agent)"), which [`lapse`] writes; a lapse clears `started_by` with the rest of the attempt, so that alone
/// can't tell (ATM-712). A task `agent` started and still names is its own too.
pub(crate) fn lapsed_for(task: &atm_common::Task, agent: &Actor) -> bool {
    let lapse = format!("lease expired ({agent})");
    task.notes()
        .last()
        .is_some_and(|n| n.kind() == Some(NoteKind::Failure) && n.text() == Some(lapse.as_str()))
        || task.started_by() == Some(agent)
}

/// The moves that put a task in review from where it is: in progress, into review; the author's own task whose claim
/// lapsed (`take_back`), started again first (from to do; one still in progress, its claim run out but not dropped
/// yet, goes straight in).
fn into_review(project: &Project, id: &TaskId, take_back: bool) -> Result<Vec<StatusCommand>> {
    let active = reviews::kind_of(project, id)?.is_some_and(|(kind, _)| kind == Kind::Active);
    Ok(if take_back && !active {
        vec![StatusCommand::Start, REVIEW]
    } else {
        vec![REVIEW]
    })
}

/// Into review, as a review's moves are tried (their note is the review's, written when they are made).
const REVIEW: StatusCommand = StatusCommand::Review { note: None };

/// A person's skip of a task in review, as a review's skip is tried (its reason is the person's, given when it is made).
const SKIP: StatusCommand = StatusCommand::Skip {
    resolution: SkipResolution::WontDo,
    reason: None,
};

/// What opening a review in `status` with the tasks `ids` does to them (§4.2's create, and tasks added to a review):
/// an agent's review waiting on its reviewers has every task checked first (ATM-631's openings), and each one's move
/// into review tried through the task table; a person's, or a draft or a live one, links them as they are. The tasks
/// to take back first (the author's own whose claim lapsed). Writes nothing.
///
/// # Errors
/// A task the openings refuse (claimed by another agent, never started by the author, blocked, finished, in another
/// open review), or one the task table won't put in review.
pub fn check_open(project: &Project, status: Status, ids: &[TaskId]) -> Result<Vec<TaskId>> {
    if status != Status::Waiting || !project.by_agent() {
        return Ok(Vec::new());
    }
    let planned = reviews::openings(project, ids)?;
    let mut take_back = Vec::new();
    let mut moves = Vec::new();
    for (id, opening) in ids.iter().zip(planned) {
        match opening {
            Opening::TakeBack => {
                take_back.push(id.clone());
                moves.push((id.clone(), into_review(project, id, true)?));
            }
            Opening::Review => moves.push((id.clone(), vec![REVIEW])),
            Opening::Link => {}
        }
    }
    check_moves(project, &moves, &|key, e| {
        Error::failed(format!(
            "{key} can't go in review, so the review isn't opened: {e}"
        ))
    })?;
    Ok(take_back)
}

/// What naming more tasks in `review` does (§4.2's tasks added): the review's rules first (its author or a decider,
/// not an ended review), then the added tasks it doesn't name yet as [`check_open`] checks a new review's. The tasks
/// to take back first. Writes nothing.
///
/// # Errors
/// What the review's rules refuse, or what [`check_open`] refuses for an added task.
pub fn check_set_tasks(
    project: &Project,
    review: &ReviewModel,
    added: &[TaskId],
    by: &Actor,
) -> Result<Vec<TaskId>> {
    review_next(review, &ReviewEvent::SetTasks, by)?;
    let store = reviews::store(project)?;
    let named =
        reviews::named(project, &*store, &atm_review::wire::header(review)).unwrap_or_default();
    let fresh: Vec<TaskId> = added
        .iter()
        .filter(|id| !named.contains(id))
        .cloned()
        .collect();
    check_open(project, review.data().status, &fresh)
}

/// The decision `command` (approve, request-changes or reject) a review makes for its tasks, its note or reason saying
/// of the review the round it was made on, and its open comments.
///
/// # Errors
/// A command that isn't a review's decision.
pub fn review_decision(review: &ReviewModel, command: Command) -> Result<StatusCommand> {
    let reference = &review.identity().reference;
    let round = review.rounds().last().map_or(1, |r| r.number.get());
    let open = review.open_comments().count();
    let note = NoteText::try_from(format!("in {reference} (round {round})"))?;
    let reason = format!(
        "{reference} round {round}: {open} open comment{}",
        if open == 1 { "" } else { "s" }
    );
    let reason = NoteText::try_from(reason)?;
    StatusCommand::decision(command, Some(note), Some(reason))
}

/// The rejection closing a review gives its tasks in review: `<review> closed`, and why when it says.
///
/// # Errors
/// A reason too long for a note.
pub fn closing_rejection(review: &ReviewModel, why: Option<&str>) -> Result<StatusCommand> {
    let reference = &review.identity().reference;
    let reason = match why {
        Some(why) => format!("{reference} closed: {why}"),
        None => format!("{reference} closed"),
    };
    Ok(StatusCommand::Reject {
        reason: NoteText::try_from(reason)?,
    })
}

/// A closed review whose task was skipped stays closed (ATM-1111): its agent's round doesn't reopen it, a person does.
///
/// # Errors
/// The first of `ids` skipped, by its key.
fn check_no_task_skipped(project: &Project, reference: &ReviewRef, ids: &[TaskId]) -> Result<()> {
    for id in ids {
        if reviews::kind_of(project, id)?.is_some_and(|(kind, _)| kind == Kind::Skipped) {
            let key = project
                .store()
                .get_task(id)?
                .map_or_else(|| id.to_string(), |t| project.task_key(t));
            return Err(Error::failed(format!(
                "{reference} is closed and its task {key} was skipped: a person reopens it (atm review reopen)"
            )));
        }
    }
    Ok(())
}

/// The moves that bring an ended review's tasks back (ATM-1111), every one tried first. A reopening puts each task
/// that left review back in it. A round on an ended review takes back each task decided in review (approved, or
/// rejected), short of asking for review, which the round's own moves do; a task done or skipped is left as it is.
/// None for any other event.
///
/// # Errors
/// A task the task table refuses a move.
fn reopenings(
    project: &Project,
    review: &ReviewModel,
    event: &Event,
    ids: &[TaskId],
) -> Result<Vec<(TaskId, Vec<StatusCommand>)>> {
    let round_reopens = matches!(event, Event::Round) && review.data().status.ended();
    if !matches!(event, Event::Reopen) && !round_reopens {
        return Ok(Vec::new());
    }
    let mut reopened = Vec::new();
    for id in ids {
        let moves = back_in_review(project, id)?;
        let in_review =
            reviews::kind_of(project, id)?.is_some_and(|(kind, _)| kind == Kind::Review);
        if !moves.is_empty() && (!round_reopens || in_review) {
            reopened.push((id.clone(), moves));
        }
    }
    let reference = &review.identity().reference;
    let what = if round_reopens { "round" } else { "reopening" };
    check_moves(project, &reopened, &|key, e| {
        Error::failed(format!(
            "{reference}'s {what} can't reach {key}, so it isn't recorded: {e}"
        ))
    })?;
    if round_reopens {
        for (_, moves) in &mut reopened {
            moves.pop();
        }
    }
    Ok(reopened)
}

/// A person's own events (ATM-1111), refused to an agent: reopening without a round (an agent reopens with its next
/// round), and skipping a review's tasks (an agent asks for it on the review).
fn check_persons_own(event: &Event, reference: &ReviewRef, by: &Actor) -> Result<()> {
    if !by.is_agent() {
        return Ok(());
    }
    match event {
        Event::Reopen => Err(Error::Refused(format!(
            "{reference} is reopened by a person; an agent reopens it with its next round (atm review round)"
        ))),
        Event::Skip => Err(Error::Refused(format!(
            "{reference}'s tasks are skipped by a person; an agent asks for it on the review"
        ))),
        _ => Ok(()),
    }
}

/// What `event` by `by` does to `review` and its tasks (§5.4's `check`): the review table's answer, then every task it
/// names that the event moves, checked through the task table on a copy. The first refusal, with its words and exit
/// code, as the commands have always said them; nothing is written.
///
/// # Errors
/// What the review's rules refuse, a task the review names that can't be found ("can't reach its tasks"), or a task
/// the task table refuses ("the decision can't reach …").
pub fn check(
    project: &Project,
    review: &ReviewModel,
    event: &Event,
    by: &Actor,
) -> Result<Outcome> {
    let reference = &review.identity().reference;
    let status = review.data().status;
    let review_event = match *event {
        Event::Submit {
            verdict,
            overriding,
            also_open,
        } => ReviewEvent::Submit {
            verdict,
            overriding,
            also_open,
        },
        Event::Round => ReviewEvent::Round,
        Event::Close { .. } | Event::Skip => ReviewEvent::Close,
        Event::Reopen => ReviewEvent::Reopen,
    };
    check_persons_own(event, reference, by)?;
    // The tasks found first (ATM-594): an event that moves them is never recorded without reaching them. Closing
    // without rejecting moves none, so it needs none found
    let ids = if let Event::Close { reject: false } = event {
        Vec::new()
    } else {
        let (what, kept) = match event {
            Event::Round => ("round", "added"),
            Event::Close { .. } => ("closing", "recorded"),
            Event::Submit { .. } => ("decision", "recorded"),
            Event::Reopen => ("reopening", "recorded"),
            Event::Skip => ("skip", "recorded"),
        };
        let store = reviews::store(project)?;
        reviews::named(project, &*store, &atm_review::wire::header(review)).map_err(|e| {
            Error::failed(format!(
                "{reference}'s {what} can't reach its tasks, so it isn't {kept}: {e}"
            ))
        })?
    };
    let next = review_next(review, &review_event, by)?;
    if matches!(event, Event::Round) && status == Status::Closed {
        check_no_task_skipped(project, reference, &ids)?;
    }
    let command = match *event {
        Event::Submit { verdict, .. } => match verdict {
            Verdict::Approve => Some(Command::Approve),
            Verdict::RequestChanges => Some(Command::RequestChanges),
            Verdict::Comment => None,
        },
        Event::Close { reject: true } => Some(Command::Reject),
        Event::Skip => Some(Command::Skip),
        Event::Close { reject: false } | Event::Round | Event::Reopen => None,
    };
    let reopened = reopenings(project, review, event, &ids)?;
    // A round puts its tasks in progress, or sent back, in review again, and first takes back the author's own task its
    // lapse sent to to do (the design's hole 1): each move tried before the round is kept, so it never waits on a task
    // in to do. A draft's round leaves its tasks as they are (ATM-713): it waits on no one yet
    let mut take_back = Vec::new();
    if matches!(event, Event::Round) && status != Status::Draft {
        let mut moves = Vec::new();
        for id in &ids {
            let Some(task) = project.store().get_task(id)? else {
                continue;
            };
            let own = by.is_agent() && lapsed_for(task, by);
            match reviews::kind_of(project, id)? {
                Some((kind, state)) if reviews::asked_into_review(kind, state) => {
                    moves.push((id.clone(), vec![REVIEW]));
                }
                Some((Kind::Todo, _)) if own => {
                    take_back.push(id.clone());
                    moves.push((id.clone(), into_review(project, id, true)?));
                }
                _ => {}
            }
        }
        check_moves(project, &moves, &|key, e| {
            Error::failed(format!(
                "{reference}'s round can't reach {key}, so it isn't added: {e}"
            ))
        })?;
    }
    let mut tasks = Vec::new();
    if let Some(command) = command {
        let change = match event {
            Event::Close { .. } => closing_rejection(review, None)?,
            Event::Skip => SKIP,
            _ => review_decision(review, command)?,
        };
        // Every task the decision changes checked before the review records it (ATM-670): all or none
        reviews::check_decision(project, &ids, &change)?;
        for id in &ids {
            if reviews::kind_of(project, id)?.is_some_and(|(kind, _)| kind == Kind::Review) {
                tasks.push((id.clone(), command));
            }
        }
    }
    if matches!(event, Event::Skip) && tasks.is_empty() {
        return Err(Error::Refused(format!(
            "{reference} has no task in review to skip"
        )));
    }
    Ok(Outcome {
        review: next.status,
        tasks,
        named: ids,
        take_back,
        reopened,
    })
}

#[cfg(test)]
mod tests;

/// A review's approval that still counts, reaching a task not in review yet (ATM-1112): into review, then approved,
/// each with `note`.
#[must_use]
pub fn standing_approval(note: &NoteText) -> [StatusCommand; 2] {
    [
        StatusCommand::Review {
            note: Some(note.clone()),
        },
        StatusCommand::Approve {
            note: Some(note.clone()),
        },
    ]
}

/// Whether a review's approval (`moves`, [`standing_approval`]) can reach task `id`: both tried before either is
/// written, so the task is never left in review without the approval (ATM-712). Writes nothing.
///
/// # Errors
/// The task table refuses one of the two moves.
pub fn check_standing_approval(
    project: &Project,
    id: &TaskId,
    moves: &[StatusCommand],
) -> Result<()> {
    check_moves(project, &[(id.clone(), moves.to_vec())], &|key, e| {
        Error::failed(format!("the review's approval can't reach {key}: {e}"))
    })
}

/// What a lapse at `now` does to a task in progress (§3.3): back to to do, with a failure note naming the agent whose
/// claim ran out, its commit kept. An event, never refused; `drop_expired_claims` applies it as it drops the claim.
pub fn lapse(
    task: &mut atm_common::Task,
    vocab: &atm_common::Vocabulary,
    claim: &atm_common::Claim,
    now: atm_common::Instant,
) {
    // Its work ended when it was last touched (ATM-721), else at the latest when its lease ran out: never now, which
    // would count the time nobody worked on it
    let last = task
        .updated_at()
        .or_else(|| claim.lease_expires_at())
        .unwrap_or(now);
    task.end_attempt(last, Some(atm_common::Outcome::Lapsed));
    task.back_to_todo(vocab, None, now, true);
    let text = format!(
        "lease expired ({})",
        claim
            .agent()
            .map_or_else(|| "None".to_string(), ToString::to_string)
    );
    // A note built by atm, short by construction: an agent's name past a note's length goes without one
    if let Ok(text) = NoteText::try_from(text) {
        task.add_note(NoteKind::Failure, &text, None, now);
    }
}

/// The actions the review page offers (§5.2): each one's [`check`] for `by`, `Ok` when it may, else the refusal whose
/// words the page shows beside it, the reader's `drafts` counted as open comments (they are sent with a decision,
/// ATM-1135). Writes nothing.
///
/// # Errors
/// The review can't be read.
pub fn can(
    project: &Project,
    reference: &ReviewRef,
    by: &Actor,
    drafts: &[String],
) -> Result<BTreeMap<&'static str, Result<()>>> {
    let review = reviews::store(project)?.review(reference)?;
    let submit = |verdict| Event::Submit {
        verdict,
        overriding: None,
        also_open: drafts,
    };
    let actions = [
        ("approve", submit(Verdict::Approve)),
        ("request_changes", submit(Verdict::RequestChanges)),
        ("comment", submit(Verdict::Comment)),
        ("round", Event::Round),
        ("close", Event::Close { reject: false }),
        ("reopen", Event::Reopen),
        ("skip", Event::Skip),
    ];
    let mut answers: BTreeMap<&'static str, Result<()>> = actions
        .into_iter()
        .map(|(name, event)| (name, check(project, &review, &event, by).map(|_| ())))
        .collect();
    // A live review's baseline (ATM-1123): the review's own rule, no task's
    let baseline =
        atm_review::rules::review_next(&review, &atm_review::rules::ReviewEvent::SetBaseline, by);
    answers.insert("baseline", baseline.map(|_| ()));
    Ok(answers)
}
