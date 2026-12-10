//! The task state machine (docs/task-states.md; the Python atm's `lib/state.py`): the status commands as transitions
//! between the six kinds, each with its guards, and what each records on the task. It refuses and records exactly as
//! the Python atm does: the same messages, exit codes, notes and key order.
//!
//! The order of checks: the resolution (skip), then whether the command applies to the task's kind, then its guards,
//! then its arguments. Only then does anything change, in one place ([`apply`]).

use atm_common::rules::{ForeignDependency, unfinished_dependencies};
use atm_common::task::{Answer, NoteKind, NoteText, Question};
use atm_common::{Actor, Error, ForeignReference, Instant, Kind, Result, Task, Vocabulary};

/// A status command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
            // docs/task-review-state-machine.md §3.2)
            Command::Review | Command::Done => &[Kind::Active, Kind::Review],
            Command::Fail | Command::Release => &[Kind::Active],
            Command::Approve | Command::RequestChanges | Command::Reject | Command::Drop => {
                &[Kind::Review]
            }
            Command::Block => &[Kind::Todo, Kind::Active],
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
    fn decision(self) -> Option<&'static str> {
        match self {
            Command::Approve => Some("approved"),
            Command::RequestChanges => Some("changes_requested"),
            Command::Reject => Some("rejected"),
            _ => None,
        }
    }
}

/// How a skipped task ended, when it isn't the default (SR-2.8).
const SKIP_RESOLUTIONS: [&str; 3] = ["wont_do", "obsolete", "duplicate"];
const WAITING_ON: [&str; 2] = ["user", "agent"];
const DECISIONS: [&str; 3] = ["approved", "changes_requested", "rejected"];

/// A status command's options, as `atm task state` and `atm task review` take them.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The status to take when the target kind has several (`--status`).
    pub status: Option<String>,
    /// A note (`--note`).
    pub note: Option<String>,
    /// A reason (`--reason`).
    pub reason: Option<String>,
    /// The task's commit (`--commit`).
    pub commit: Option<String>,
    /// Who a blocked task waits on (`--on`).
    pub waiting_on: Option<String>,
    /// A blocked task's open questions (`--question`).
    pub questions: Vec<String>,
    /// The answers to a blocked task's questions (`--answer`).
    pub answers: Vec<String>,
    /// How a skipped task ended (`--resolution`).
    pub resolution: Option<String>,
    /// The task a duplicate duplicates (`--duplicate-of`).
    pub duplicate_of: Option<String>,
}

fn fail(message: impl Into<String>) -> Error {
    Error::failed(message)
}

fn usage(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

/// `skip`'s resolution, checked (a done task is done, T-438), with the task it may duplicate.
fn check_resolution(task_id: &str, options: &Options) -> Result<String> {
    let resolution = options
        .resolution
        .clone()
        .filter(|r| !r.is_empty())
        .unwrap_or_else(|| "wont_do".into());
    if !SKIP_RESOLUTIONS.contains(&resolution.as_str()) {
        return Err(usage(format!(
            "--resolution must be one of {}",
            SKIP_RESOLUTIONS.join(", ")
        )));
    }
    if options.duplicate_of.is_some() && resolution != "duplicate" {
        return Err(usage("--duplicate-of goes with --resolution duplicate"));
    }
    if options.duplicate_of.as_deref() == Some(task_id) {
        return Err(usage(format!("{task_id} can't be a duplicate of itself")));
    }
    Ok(resolution)
}

/// What a command was given to write on the task, each a text that fits in a note.
struct CommandTexts {
    note: Option<NoteText>,
    reason: Option<NoteText>,
    questions: Vec<Question>,
    answers: Vec<Answer>,
}

impl CommandTexts {
    /// The note, when one was given that says something.
    fn note(&self) -> Option<&NoteText> {
        self.note.as_ref().filter(|n| !n.as_str().is_empty())
    }

    /// The reason, when one was given that says something.
    fn reason(&self) -> Option<&NoteText> {
        self.reason.as_ref().filter(|r| !r.as_str().is_empty())
    }
}

/// Every command: notes, reasons, questions and answers fit in a note; a block says what it waits for.
fn check_arguments(command: Command, options: &Options) -> Result<CommandTexts> {
    let note = options
        .note
        .as_deref()
        .map(NoteText::try_from)
        .transpose()?;
    let reason = options
        .reason
        .as_deref()
        .map(NoteText::try_from)
        .transpose()?;
    let questions = options
        .questions
        .iter()
        .map(|q| Question::try_from(q.as_str()))
        .collect::<Result<Vec<_>>>()?;
    let has_reason = options.reason.as_deref().is_some_and(|r| !r.is_empty());
    if matches!(command, Command::Reject | Command::RequestChanges) && !has_reason {
        return Err(usage("a review that isn't approved says why: --reason"));
    }
    if command == Command::Block {
        if !options
            .waiting_on
            .as_deref()
            .is_some_and(|w| WAITING_ON.contains(&w))
        {
            return Err(usage(format!("--on must be {}", WAITING_ON.join(" or "))));
        }
        if options.questions.is_empty() && !has_reason {
            return Err(usage(
                "say what it waits for: --question (repeatable) or --reason",
            ));
        }
    }
    let answers = options
        .answers
        .iter()
        .map(|a| Answer::try_from(a.as_str()))
        .collect::<Result<Vec<_>>>()?;
    Ok(CommandTexts {
        note,
        reason,
        questions,
        answers,
    })
}

/// The guards of a command on a task in `kind`, in the order the Python machine runs them.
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
    let id = task.id().unwrap_or_default().to_string();
    let review_state = task.review_state().map(String::from);
    let state_is = |s: &str| review_state.as_deref() == Some(s);
    match command {
        Command::Start => {
            if kind == Kind::Review && !atm_common::rules::awaits_agent(review_state.as_deref()) {
                return Err(fail(format!(
                    "can't start {id}: it waits for its review (atm task review approve or request-changes {id} decides it)"
                )));
            }
            let blocking = unfinished_dependencies(vocab, tasks, task, archived, foreign)?;
            if !blocking.is_empty() {
                let each: Vec<String> = blocking
                    .iter()
                    .map(|(d, s)| format!("{d} ({})", s.as_deref().unwrap_or("None")))
                    .collect();
                return Err(fail(format!(
                    "can't start {id}: waiting on {}",
                    each.join(", ")
                )));
            }
        }
        Command::Done => {
            // An agent finishing a `blocker` or `async` task asks for the review instead (SR-3.8)
            let mode = vocab.effective_review(task);
            if (mode == "blocker" || mode == "async")
                && agent.is_some_and(Actor::is_agent)
                && kind == Kind::Active
            {
                return Err(usage(format!(
                    "{id} is reviewed ({mode}): open its code review with atm review create --task {id} --range \
                     BASE..HEAD --summary-file F (atm docs reviews)"
                )));
            }
            if kind == Kind::Review && !state_is("approved") {
                return Err(fail(format!(
                    "can't finish {id}: its review isn't approved (atm task review approve {id} decides it)"
                )));
            }
        }
        // From review, only a review sent back asks for it again (its round); waiting, or decided otherwise, it is
        // the review's to decide
        Command::Review if kind == Kind::Review && !state_is("changes_requested") => {
            return Err(fail(format!(
                "can't ask for {id}'s review again: it is in review, {} (a round asks again only once changes are \
                 requested)",
                review_state
                    .as_deref()
                    .unwrap_or("waiting")
                    .replace('_', " ")
            )));
        }
        Command::Drop | Command::Skip if kind == Kind::Review && !state_is("rejected") => {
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

/// Apply `command` to `task`; returns its status before the command (none when it had none). `tasks` are the project's working tasks (for
/// dependencies), `archived(id)` whether the archive has a task, `foreign` another project's task a dependency names,
/// `agent` who runs it, `stamp` the time.
///
/// # Errors
/// The command doesn't apply to the task's kind, a guard refuses it, or its options don't fit; the message says why.
#[allow(clippy::too_many_arguments)] // reason: the task, its project and the command, as the Python change_status takes them
pub fn change_status(
    task: &mut Task,
    command: Command,
    options: &Options,
    vocab: &Vocabulary,
    tasks: &[&Task],
    agent: Option<&Actor>,
    stamp: Instant,
    archived: &atm_common::rules::ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<Option<String>> {
    let id = task.id().unwrap_or_default().to_string();
    let current = task.status().map(String::from);
    let kind = task.kind(vocab).unwrap_or(Kind::Todo);
    // The questions an unblock answers, read before going back to to do clears them
    let asked: Vec<Question> = task.questions().cloned().collect();
    let resolution = if command == Command::Skip {
        Some(check_resolution(&id, options)?)
    } else {
        None
    };
    if !command.sources().contains(&kind) {
        let expected: Vec<&str> = command
            .sources()
            .iter()
            .flat_map(|k| vocab.statuses_of(*k))
            .collect();
        return Err(fail(format!(
            "can't {} {id}: it is {}, not {}",
            command.name(),
            current.as_deref().unwrap_or("None"),
            expected.join(" or ")
        )));
    }
    check_guards(command, kind, task, vocab, tasks, agent, archived, foreign)?;
    let texts = check_arguments(command, options)?;
    apply(
        task,
        command,
        kind,
        options,
        &texts,
        vocab,
        agent,
        stamp,
        current.as_deref(),
        &asked,
        resolution.as_deref(),
    )?;
    Ok(current)
}

/// Record the command on the task, in the order the Python atm does (it shapes the key order in `tasks.json`).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // reason: one branch per command, as the Python _apply has them
fn apply(
    task: &mut Task,
    command: Command,
    old: Kind,
    options: &Options,
    texts: &CommandTexts,
    vocab: &Vocabulary,
    agent: Option<&Actor>,
    stamp: Instant,
    current: Option<&str>,
    asked: &[Question],
    resolution: Option<&str>,
) -> Result<()> {
    let new = command.destination();
    let note = texts.note();
    let reason = texts.reason();
    // A note atm words from what was given: a note's text still
    let worded = |text: String| NoteText::try_from(text);
    // A block's or a review's start goes when the task moves on: keep each interval, so waiting time can be measured
    if old == Kind::Blocked {
        task.end_block(stamp);
    } else if old == Kind::Review && (new != Kind::Review || command == Command::Review) {
        // The round ends when the reviewer decided, with its outcome (SR-3.9)
        task.end_review_round(stamp, &DECISIONS);
    }
    // A new round of review (from changes requested too) starts without the last one's decision
    if new != Kind::Review || command == Command::Review {
        task.forget_review_decision();
    }

    if new == Kind::Todo {
        // Reopening, dropping a rejected task or failing one undoes its work; releasing or unblocking it doesn't
        let keep_commit = !matches!(command, Command::Reopen | Command::Drop | Command::Fail);
        task.back_to_todo(vocab, agent, stamp, keep_commit);
        if command == Command::Unblock {
            task.add_answers(asked, &texts.answers, agent, stamp);
        }
        match command {
            Command::Fail => {
                let default = worded("verification failed".into())?;
                task.add_note(NoteKind::Failure, reason.unwrap_or(&default), agent, stamp);
            }
            Command::Reopen => {
                let given = options.reason.as_deref().unwrap_or("None");
                let text = worded(format!("Reopened: {given}"))?;
                task.add_note(NoteKind::Note, &text, agent, stamp);
            }
            _ => {
                if let Some(note) = note {
                    task.add_note(NoteKind::Handoff, note, agent, stamp);
                }
            }
        }
        return Ok(());
    }

    let status = if command.decision().is_some() && options.status.is_none() {
        // It stays in its review status (a project may have several)
        current.unwrap_or_default().to_string()
    } else {
        vocab.status_for(new, options.status.as_deref())?
    };
    task.set_status(&status);
    task.touch(agent, stamp);
    let name = agent.map(ToString::to_string);
    let named = name.as_deref().filter(|a| !a.is_empty());

    match command {
        Command::Block => {
            // Who started it stays visible while it waits; unblock returns it to to-do and clears the attempt
            // What it waits on was checked to be one of WAITING_ON
            let waiting_on = options.waiting_on.as_deref().unwrap_or_default();
            task.block(waiting_on, &texts.questions, stamp);
            if let Some(reason) = reason {
                task.add_note(NoteKind::Note, reason, agent, stamp);
            }
        }
        Command::Review => {
            // The work ends here: the review isn't agent work (DM-4.1); done keeps this timestamp
            task.request_review(stamp);
            if let Some(note) = note {
                task.add_note(NoteKind::Review, note, agent, stamp);
            }
        }
        Command::Approve | Command::RequestChanges | Command::Reject => {
            task.decide_review(command.decision().unwrap_or_default(), stamp);
            if command == Command::Approve {
                let text = worded(
                    note.map_or_else(|| "Approved".to_string(), |n| format!("Approved: {n}")),
                )?;
                task.add_note(NoteKind::Note, &text, agent, stamp);
            } else {
                let no_reason = worded("None".into())?;
                task.add_note(
                    NoteKind::Rejection,
                    reason.unwrap_or(&no_reason),
                    agent,
                    stamp,
                );
            }
        }
        Command::Skip => {
            task.skip(
                stamp,
                // None means the default, won't do
                resolution.filter(|r| *r != "wont_do"),
                options.duplicate_of.as_deref().filter(|d| !d.is_empty()),
            );
            let text = worded(format!(
                "Skipped: {}",
                options.reason.as_deref().unwrap_or("None")
            ))?;
            task.add_note(NoteKind::Note, &text, agent, stamp);
        }
        Command::Start => {
            task.start(stamp, named);
        }
        Command::Done => {
            task.complete(
                stamp,
                named,
                options.commit.as_deref().filter(|c| !c.is_empty()),
            );
            // A batch task an agent finishes waits for the end-of-sprint review (SR-4.4): its note is what to check
            let batch = old == Kind::Active
                && agent.is_some_and(Actor::is_agent)
                && vocab.effective_review(task) == "batch";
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
        Command::Fail | Command::Release | Command::Drop | Command::Unblock | Command::Reopen => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
