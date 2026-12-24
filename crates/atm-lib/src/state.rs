//! The task state machine (docs/task-states.md): the status commands as transitions
//! between the six kinds, each with its guards, and what each records on the task.
//!
//! A command comes with its own arguments, typed ([`StatusCommand`]): the front ends refuse a missing or malformed one
//! before the task is looked at. The order of checks here: a skip as a duplicate of the task itself, then whether the
//! command applies to the task's kind, then its guards. Only then does anything change, in one place ([`apply`]).

use atm_common::collection::Feature;
use atm_common::rules::{ForeignDependency, unfinished_dependencies};
use atm_common::task::{Answer, NoteKind, NoteText, Question};
use atm_common::{
    Actor, BlockedOn, CommitSha, Error, ForeignReference, Instant, Kind, Result, ReviewMode,
    ReviewState, StatusId, Task, TaskId, TaskReference, TaskResolution, Vocabulary,
};

/// A status command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum Command {
    /// To do (or back from review) -> in progress.
    Start,
    /// In progress -> in review.
    Review,
    /// In progress, or approved in review -> done.
    Done,
    /// In progress -> to do, with a failure note.
    Fail,
    /// In progress -> to do, with a handoff.
    Release,
    /// A review's decision: approved (it stays in review).
    Approve,
    /// A review's decision: changes asked for (it stays in review).
    RequestChanges,
    /// A review's decision: rejected (it stays in review).
    Reject,
    /// A rejected review -> to do, its work dropped.
    Drop,
    /// To do or in progress -> blocked.
    Block,
    /// Blocked -> to do, with the answers.
    Unblock,
    /// Done or skipped -> to do.
    Reopen,
    /// Any open state (review once rejected) -> skipped.
    Skip,
}

impl Command {
    /// The feature of a collection's policy it needs (ADR-019): starting is a claim, a review's moves are code reviews;
    /// none for the rest, which every collection has.
    #[must_use]
    pub fn feature(self) -> Option<Feature> {
        match self {
            Self::Start | Self::Fail | Self::Release | Self::Block | Self::Unblock => {
                Some(Feature::Claims)
            }
            Self::Review | Self::Approve | Self::RequestChanges | Self::Reject | Self::Drop => {
                Some(Feature::Reviews)
            }
            Self::Done | Self::Reopen | Self::Skip => None,
        }
    }

    /// Every command.
    pub const ALL: [Command; 13] = [
        Command::Start,
        Command::Review,
        Command::Done,
        Command::Fail,
        Command::Release,
        Command::Approve,
        Command::RequestChanges,
        Command::Reject,
        Command::Drop,
        Command::Block,
        Command::Unblock,
        Command::Reopen,
        Command::Skip,
    ];

    /// The command's name, as messages say it (`request-changes`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Command::Start => "start",
            Command::Review => "review",
            Command::Done => "done",
            Command::Fail => "fail",
            Command::Release => "release",
            Command::Approve => "approve",
            Command::RequestChanges => "request-changes",
            Command::Reject => "reject",
            Command::Drop => "drop",
            Command::Block => "block",
            Command::Unblock => "unblock",
            Command::Reopen => "reopen",
            Command::Skip => "skip",
        }
    }

    /// The kinds a task may be in for the command, in the kinds' order.
    #[must_use]
    pub fn sources(self) -> &'static [Kind] {
        match self {
            Command::Start => &[Kind::Todo, Kind::Review],
            // Review from review: in review again once changes were requested, a round (ATM-713,
            // docs/task-review-state-machine.md §3.2); from to do, a person's, on an approval that still counts
            // (ATM-1112: the claim given back, CMD-639). Block from review too, a person's (ATM-1111): the block is
            // the task's, its review stays as it is
            Command::Review | Command::Block => &[Kind::Todo, Kind::Active, Kind::Review],
            // Done from blocked too, a person's (ATM-1150): their decision settles the block
            Command::Done => &[Kind::Active, Kind::Review, Kind::Blocked],
            Command::Fail | Command::Release => &[Kind::Active],
            Command::Approve | Command::RequestChanges | Command::Reject | Command::Drop => {
                &[Kind::Review]
            }
            Command::Unblock => &[Kind::Blocked],
            Command::Reopen => &[Kind::Done, Kind::Skipped],
            Command::Skip => &[Kind::Todo, Kind::Active, Kind::Review, Kind::Blocked],
        }
    }

    /// The kind the command leaves the task in.
    #[must_use]
    pub fn destination(self) -> Kind {
        match self {
            Command::Start => Kind::Active,
            Command::Review | Command::Approve | Command::RequestChanges | Command::Reject => {
                Kind::Review
            }
            Command::Done => Kind::Done,
            Command::Fail
            | Command::Release
            | Command::Drop
            | Command::Unblock
            | Command::Reopen => Kind::Todo,
            Command::Block => Kind::Blocked,
            Command::Skip => Kind::Skipped,
        }
    }

    /// The review state a review's decision records.
    fn decision(self) -> Option<ReviewState> {
        match self {
            Command::Approve => Some(ReviewState::Approved),
            Command::RequestChanges => Some(ReviewState::ChangesRequested),
            Command::Reject => Some(ReviewState::Rejected),
            _ => None,
        }
    }
}

fn fail(message: impl Into<String>) -> Error {
    Error::failed(message)
}

fn usage(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

/// A note or a reason given to a command (`--note`, `--reason`): none when none was given, or an empty one.
///
/// # Errors
/// A text longer than a note (exit code 2).
pub fn given_note(text: Option<&str>) -> Result<Option<NoteText>> {
    text.filter(|t| !t.is_empty())
        .map(NoteText::try_from)
        .transpose()
}

/// Who a blocked task waits on, as `--on` names it (`user` or `agent`).
///
/// # Errors
/// Anything else, or none (exit code 2).
pub fn blocked_on(name: Option<&str>) -> Result<BlockedOn> {
    name.and_then(BlockedOn::parse)
        .ok_or_else(|| usage("--on must be user or agent"))
}

/// What a blocked task waits for: its open questions, a reason, or both, never neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockCause {
    questions: Vec<Question>,
    reason: Option<NoteText>,
}

impl BlockCause {
    /// The `questions` asked, and the `reason`.
    ///
    /// # Errors
    /// Neither (exit code 2).
    pub fn new(questions: Vec<Question>, reason: Option<NoteText>) -> Result<Self> {
        if questions.is_empty() && reason.as_ref().is_none_or(|r| r.as_str().is_empty()) {
            return Err(usage(
                "say what it waits for: --question (repeatable) or --reason",
            ));
        }
        Ok(Self { questions, reason })
    }
}

/// How a skipped task ended (SR-2.8): `wont_do` (the default, stored as nothing), `obsolete` or `duplicate`, a
/// duplicate perhaps naming the task it duplicates.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipResolution {
    WontDo,
    Obsolete,
    Duplicate { of: Option<TaskId> },
}

impl SkipResolution {
    /// `resolution` as `--resolution` names it (none or empty: won't do), with the task a duplicate duplicates.
    ///
    /// # Errors
    /// Another resolution, or a task duplicated by one that isn't a duplicate (exit code 2).
    pub fn parse(resolution: Option<&str>, duplicate_of: Option<TaskId>) -> Result<Self> {
        let resolution = match resolution.filter(|r| !r.is_empty()) {
            None | Some("wont_do") => Self::WontDo,
            Some("obsolete") => Self::Obsolete,
            Some("duplicate") => return Ok(Self::Duplicate { of: duplicate_of }),
            Some(_) => {
                return Err(usage(
                    "--resolution must be one of wont_do, obsolete, duplicate",
                ));
            }
        };
        if duplicate_of.is_some() {
            return Err(usage("--duplicate-of goes with --resolution duplicate"));
        }
        Ok(resolution)
    }

    /// Its resolution on the task; none for the default, won't do.
    fn stored(&self) -> Option<TaskResolution> {
        match self {
            Self::WontDo => None,
            Self::Obsolete => Some(TaskResolution::Obsolete),
            Self::Duplicate { .. } => Some(TaskResolution::Duplicate),
        }
    }
}

/// A status command with what it takes, as the front ends build it from their options (`atm task state`, `atm task
/// review`, a review's decision); [`Command`] is which one it is. What `--status` picks among the target kind's
/// statuses is [`change_status`]'s own argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusCommand {
    Start,
    /// What a reviewer should check.
    Review {
        note: Option<NoteText>,
    },
    /// How the work ended, and its commit.
    Done {
        note: Option<NoteText>,
        commit: Option<CommitSha>,
    },
    /// Why the attempt failed ("verification failed" without one).
    Fail {
        reason: Option<NoteText>,
    },
    Release {
        handoff: Option<NoteText>,
    },
    /// What is left to do, or a word for the agent.
    Approve {
        note: Option<NoteText>,
    },
    /// What needs to change.
    RequestChanges {
        reason: NoteText,
    },
    Reject {
        reason: NoteText,
    },
    Drop {
        handoff: Option<NoteText>,
    },
    Block {
        on: BlockedOn,
        cause: BlockCause,
    },
    Unblock {
        answers: Vec<Answer>,
        handoff: Option<NoteText>,
    },
    Reopen {
        reason: Option<NoteText>,
    },
    Skip {
        resolution: SkipResolution,
        reason: Option<NoteText>,
    },
}

impl StatusCommand {
    /// Which command it is.
    #[must_use]
    pub fn command(&self) -> Command {
        match self {
            Self::Start => Command::Start,
            Self::Review { .. } => Command::Review,
            Self::Done { .. } => Command::Done,
            Self::Fail { .. } => Command::Fail,
            Self::Release { .. } => Command::Release,
            Self::Approve { .. } => Command::Approve,
            Self::RequestChanges { .. } => Command::RequestChanges,
            Self::Reject { .. } => Command::Reject,
            Self::Drop { .. } => Command::Drop,
            Self::Block { .. } => Command::Block,
            Self::Unblock { .. } => Command::Unblock,
            Self::Reopen { .. } => Command::Reopen,
            Self::Skip { .. } => Command::Skip,
        }
    }

    /// A review's decision `command` (approve, request-changes or reject), with its note or reason: an approval's
    /// note, else the reason a review that isn't approved gives.
    ///
    /// # Errors
    /// A command that isn't a review's decision (exit code 1), or a decision that isn't approved without a reason
    /// (exit code 2).
    pub fn decision(
        command: Command,
        note: Option<NoteText>,
        reason: Option<NoteText>,
    ) -> Result<Self> {
        let required = |reason: Option<NoteText>| {
            reason
                .filter(|r| !r.as_str().is_empty())
                .ok_or_else(|| usage("a review that isn't approved says why: --reason"))
        };
        match command {
            Command::Approve => Ok(Self::Approve { note }),
            Command::RequestChanges => Ok(Self::RequestChanges {
                reason: required(reason)?,
            }),
            Command::Reject => Ok(Self::Reject {
                reason: required(reason)?,
            }),
            other => Err(fail(format!("{} isn't a review's decision", other.name()))),
        }
    }

    /// Why, when it was given one: a failure's, a reopening's, a skip's, a decision that isn't approved, a block's.
    #[must_use]
    pub fn reason(&self) -> Option<&NoteText> {
        match self {
            Self::Fail { reason } | Self::Reopen { reason } | Self::Skip { reason, .. } => {
                reason.as_ref()
            }
            Self::RequestChanges { reason } | Self::Reject { reason } => Some(reason),
            Self::Block { cause, .. } => cause.reason.as_ref(),
            _ => None,
        }
    }

    /// The answers an unblock gives; none for the others.
    #[must_use]
    pub fn answers(&self) -> &[Answer] {
        match self {
            Self::Unblock { answers, .. } => answers,
            _ => &[],
        }
    }

    /// The task a skipped duplicate duplicates, when it names one.
    #[must_use]
    pub fn duplicate_of(&self) -> Option<&TaskId> {
        match self {
            Self::Skip {
                resolution: SkipResolution::Duplicate { of },
                ..
            } => of.as_ref(),
            _ => None,
        }
    }

    /// The note it writes as it is (a review's, an outcome, an approval's, a handoff), when it has one that says
    /// something.
    fn note(&self) -> Option<&NoteText> {
        let note = match self {
            Self::Review { note } | Self::Done { note, .. } | Self::Approve { note } => note,
            Self::Release { handoff } | Self::Drop { handoff } | Self::Unblock { handoff, .. } => {
                handoff
            }
            _ => return None,
        };
        note.as_ref().filter(|n| !n.as_str().is_empty())
    }
}

/// The guards of a command on a task in `kind`, in the order they run.
#[expect(
    clippy::too_many_arguments,
    reason = "the command, the task and its project, and where its dependencies are found"
)]
fn check_guards(
    command: Command,
    kind: Kind,
    task: &Task,
    vocab: &Vocabulary,
    tasks: &[&Task],
    agent: Option<&Actor>,
    archived: &atm_common::rules::ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<()> {
    let id = task.id().map(ToString::to_string).unwrap_or_default();
    let review_state = task.review_state();
    let state_is = |s: ReviewState| review_state == Some(s);
    let by_person = agent.is_some_and(|a| !a.is_agent());
    match command {
        Command::Start => {
            if kind == Kind::Review && !review_state.is_some_and(ReviewState::awaits_agent) {
                return Err(fail(format!(
                    "can't start {id}: it waits for its review (atm task review approve or request-changes {id} decides it)"
                )));
            }
            let blocking = unfinished_dependencies(vocab, tasks, task, archived, foreign)?;
            if !blocking.is_empty() {
                let each: Vec<String> = blocking
                    .iter()
                    .map(|(d, s)| match s {
                        Some(s) => format!("{d} ({s})"),
                        None => format!("{d} (None)"),
                    })
                    .collect();
                return Err(fail(format!(
                    "can't start {id}: waiting on {}",
                    each.join(", ")
                )));
            }
        }
        Command::Done => {
            // A blocked task waits on someone's answer: a person may decide it done instead (ATM-1150), an agent waits
            if kind == Kind::Blocked && !by_person {
                return Err(fail(format!(
                    "can't done {id}: it is blocked, waiting on an answer (a person may finish it, or answer it with \
                     atm task state {id} todo --answer …)"
                )));
            }
            // An agent finishing a `blocker` or `async` task asks for the review instead (SR-3.8)
            let mode = vocab.effective_review(task);
            if matches!(mode, ReviewMode::Blocker | ReviewMode::Async)
                && agent.is_some_and(Actor::is_agent)
                && kind == Kind::Active
            {
                return Err(usage(format!(
                    "{id} is reviewed ({mode}): open its code review with atm review create --task {id} --range \
                     BASE..HEAD --summary-file F (atm docs reviews)"
                )));
            }
            if kind == Kind::Review && !state_is(ReviewState::Approved) {
                return Err(fail(format!(
                    "can't finish {id}: its review isn't approved (atm task review approve {id} decides it)"
                )));
            }
        }
        // From review, only a review sent back asks for it again (its round); waiting, or decided otherwise, it is
        // the review's to decide
        Command::Review if kind == Kind::Review && !state_is(ReviewState::ChangesRequested) => {
            return Err(fail(format!(
                "can't ask for {id}'s review again: it is in review, {} (a round asks again only once changes are \
                 requested)",
                review_state
                    .unwrap_or(ReviewState::Waiting)
                    .name()
                    .replace('_', " ")
            )));
        }
        // In review from to do is a person's (ATM-1112): an agent starts a task before its work is reviewed
        Command::Review if kind == Kind::Todo && agent.is_some_and(Actor::is_agent) => {
            return Err(fail(format!(
                "can't put {id} in review from to do: start it first (atm task state {id} in_progress)"
            )));
        }
        // A person blocks a task in review in one step (ATM-1111); an agent's work there waits on its review
        Command::Block if kind == Kind::Review && !by_person => {
            return Err(fail(format!(
                "can't block {id}: it is in review, and a person blocks a task in review"
            )));
        }
        // A person skips a task in review in one step (ATM-1111): skipping is their decision, and closes its review
        Command::Skip if kind == Kind::Review && by_person => {}
        Command::Drop | Command::Skip
            if kind == Kind::Review && !state_is(ReviewState::Rejected) =>
        {
            let way = if command == Command::Drop {
                "send back to to do"
            } else {
                "skip"
            };
            return Err(fail(format!(
                "can't {way} {id}: its review isn't rejected (atm task review reject {id} --reason … decides it)"
            )));
        }
        _ => {}
    }
    Ok(())
}

/// Apply `change` to `task`, into `status` when the kind it goes to has several (`--status`; none: the kind's first);
/// returns its status before (none when it had none). `tasks` are the project's working tasks (for dependencies),
/// `archived(id)` whether the archive has a task, `foreign` another project's task a dependency names, `agent` who runs
/// it, `stamp` the time.
///
/// # Errors
/// A skip as a duplicate of the task itself, a command that doesn't apply to the task's kind, a guard that refuses it,
/// or a note it words that is too long; the message says why.
#[allow(clippy::too_many_arguments)] // reason: the task, its project and the command
pub fn change_status(
    task: &mut Task,
    change: &StatusCommand,
    status: Option<&str>,
    vocab: &Vocabulary,
    tasks: &[&Task],
    agent: Option<&Actor>,
    stamp: Instant,
    archived: &atm_common::rules::ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<Option<StatusId>> {
    let command = change.command();
    let id = task.id().map(ToString::to_string).unwrap_or_default();
    let current = task.status().cloned();
    let kind = task.kind(vocab).unwrap_or(Kind::Todo);
    // The questions an unblock answers, read before going back to to do clears them
    let asked: Vec<Question> = task.questions().cloned().collect();
    if change.duplicate_of().is_some_and(|d| d.as_str() == id) {
        return Err(usage(format!("{id} can't be a duplicate of itself")));
    }
    if let Some(feature) = command.feature() {
        vocab.collection.require(feature)?;
    }
    if !command.sources().contains(&kind) {
        let expected: Vec<&str> = command
            .sources()
            .iter()
            .flat_map(|k| vocab.statuses_of(*k))
            .map(StatusId::as_str)
            .collect();
        return Err(fail(format!(
            "can't {} {id}: it is {}, not {}",
            command.name(),
            current.as_ref().map_or("None", StatusId::as_str),
            expected.join(" or ")
        )));
    }
    check_guards(command, kind, task, vocab, tasks, agent, archived, foreign)?;
    apply(
        task,
        change,
        kind,
        status,
        vocab,
        agent,
        stamp,
        current.as_ref(),
        &asked,
    )?;
    Ok(current)
}

/// Record the command on the task, in an order kept (it shapes the key order in `tasks.json`).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // reason: one branch per command
fn apply(
    task: &mut Task,
    change: &StatusCommand,
    old: Kind,
    status: Option<&str>,
    vocab: &Vocabulary,
    agent: Option<&Actor>,
    stamp: Instant,
    current: Option<&StatusId>,
    asked: &[Question],
) -> Result<()> {
    let command = change.command();
    let new = command.destination();
    let note = change.note();
    let reason = change.reason().filter(|r| !r.as_str().is_empty());
    // A note atm words from what was given: a note's text still
    let worded = |text: String| NoteText::try_from(text);
    // A block's or a review's start goes when the task moves on: keep each interval, so waiting time can be measured
    if old == Kind::Blocked {
        task.end_block(stamp);
    } else if old == Kind::Review && (new != Kind::Review || command == Command::Review) {
        // The round ends when the reviewer decided, with its outcome (SR-3.9)
        task.end_review_round(stamp);
    }
    // A new round of review (from changes requested too) starts without the last one's decision
    if new != Kind::Review || command == Command::Review {
        task.forget_review_decision();
    }

    // Back to to do, the task's status is the vocabulary's (`back_to_todo`); any other, set here
    if new != Kind::Todo {
        let status = if command.decision().is_some()
            && status.is_none()
            && let Some(current) = current
        {
            // It stays in its review status (a project may have several)
            current.clone()
        } else {
            vocab.status_for(new, status)?
        };
        task.set_status(&status);
        task.touch(agent, stamp);
    }

    match change {
        StatusCommand::Block { on, cause } => {
            // Who started it stays visible while it waits; unblock returns it to to-do and clears the attempt
            task.block(*on, &cause.questions, stamp);
            if let Some(reason) = reason {
                task.add_note(NoteKind::Note, reason, agent, stamp);
            }
        }
        StatusCommand::Review { .. } => {
            // The work ends here: the review isn't agent work (DM-4.1); done keeps this timestamp
            task.request_review(stamp);
            if let Some(note) = note {
                task.add_note(NoteKind::Review, note, agent, stamp);
            }
        }
        StatusCommand::Approve { .. } => {
            task.decide_review(ReviewState::Approved, stamp);
            let text =
                worded(note.map_or_else(|| "Approved".to_string(), |n| format!("Approved: {n}")))?;
            task.add_note(NoteKind::Note, &text, agent, stamp);
        }
        StatusCommand::RequestChanges { .. } | StatusCommand::Reject { .. } => {
            if let Some(decision) = command.decision() {
                task.decide_review(decision, stamp);
            }
            let no_reason = worded("None".into())?;
            task.add_note(
                NoteKind::Rejection,
                reason.unwrap_or(&no_reason),
                agent,
                stamp,
            );
        }
        StatusCommand::Skip { resolution, .. } => {
            task.skip(
                stamp,
                // None means the default, won't do
                resolution.stored(),
                change
                    .duplicate_of()
                    .map(|d| TaskReference::Task(d.clone()))
                    .as_ref(),
            );
            let text = worded(format!(
                "Skipped: {}",
                reason.map_or("None", NoteText::as_str)
            ))?;
            task.add_note(NoteKind::Note, &text, agent, stamp);
        }
        StatusCommand::Start => {
            task.start(stamp, agent);
        }
        StatusCommand::Done { commit, .. } => {
            if old == Kind::Blocked {
                task.stop_waiting();
            }
            task.complete(stamp, agent, commit.as_ref());
            // A batch task an agent finishes waits for the end-of-sprint review (SR-4.4): its note is what to check
            let batch = old == Kind::Active
                && agent.is_some_and(Actor::is_agent)
                && vocab.effective_review(task) == ReviewMode::Batch;
            if batch {
                task.await_sprint_review();
            }
            if let Some(note) = note {
                let kind = if batch {
                    NoteKind::Review
                } else {
                    NoteKind::Outcome
                };
                task.add_note(kind, note, agent, stamp);
            }
        }
        StatusCommand::Fail { .. }
        | StatusCommand::Release { .. }
        | StatusCommand::Drop { .. }
        | StatusCommand::Unblock { .. }
        | StatusCommand::Reopen { .. } => {
            // Reopening, dropping a rejected task or failing one undoes its work; releasing or unblocking it doesn't
            let keep_commit = !matches!(command, Command::Reopen | Command::Drop | Command::Fail);
            task.back_to_todo(vocab, agent, stamp, keep_commit);
            if command == Command::Unblock {
                task.add_answers(asked, change.answers(), agent, stamp);
            }
            match command {
                Command::Fail => {
                    let default = worded("verification failed".into())?;
                    task.add_note(NoteKind::Failure, reason.unwrap_or(&default), agent, stamp);
                }
                Command::Reopen => {
                    let given = reason.map_or("None", NoteText::as_str);
                    let text = worded(format!("Reopened: {given}"))?;
                    task.add_note(NoteKind::Note, &text, agent, stamp);
                }
                _ => {
                    if let Some(note) = note {
                        task.add_note(NoteKind::Handoff, note, agent, stamp);
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod test_support;
