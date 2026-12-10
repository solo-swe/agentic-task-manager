//! The task state machine (docs/task-states.md; the Python atm's `lib/state.py`): the status commands as transitions
//! between the six kinds, each with its guards, and what each records on the task. It refuses and records exactly as
//! the Python atm does: the same messages, exit codes, notes and key order.
//!
//! A command comes with its own arguments, typed ([`StatusCommand`]): the front ends refuse a missing or malformed one
//! before the task is looked at. The order of checks here: a skip as a duplicate of the task itself, then whether the
//! command applies to the task's kind, then its guards. Only then does anything change, in one place ([`apply`]).

use atm_common::rules::{ForeignDependency, unfinished_dependencies};
use atm_common::task::{Answer, NoteKind, NoteText, Question};
use atm_common::{Actor, Error, ForeignReference, Instant, Kind, Result, Task, TaskId, Vocabulary};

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

const DECISIONS: [&str; 3] = ["approved", "changes_requested", "rejected"];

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

/// Who a blocked task waits on (`--on`): stored as its name on the task (`waiting_on`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockedOn {
    /// The user decides.
    User,
    /// An agent decides.
    Agent,
}

impl BlockedOn {
    /// Its name, as `--on` and the task file have it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Agent => "agent",
        }
    }

    /// `name` (`user` or `agent`).
    ///
    /// # Errors
    /// Anything else, or none (exit code 2).
    pub fn parse(name: Option<&str>) -> Result<Self> {
        match name {
            Some("user") => Ok(Self::User),
            Some("agent") => Ok(Self::Agent),
            _ => Err(usage("--on must be user or agent")),
        }
    }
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
#[derive(Debug, Clone, PartialEq, Eq)]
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

    /// Its name on the task; none for the default, won't do.
    fn stored(&self) -> Option<&'static str> {
        match self {
            Self::WontDo => None,
            Self::Obsolete => Some("obsolete"),
            Self::Duplicate { .. } => Some("duplicate"),
        }
    }
}

/// The commit a finished task names (`--commit`): a SHA, short or full, as given; never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit(String);

impl Commit {
    /// `sha` as a commit; none for an empty one (none given).
    #[must_use]
    pub fn of(sha: &str) -> Option<Self> {
        (!sha.is_empty()).then(|| Self(sha.to_string()))
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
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
        commit: Option<Commit>,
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

/// Apply `change` to `task`, into `status` when the kind it goes to has several (`--status`; none: the kind's first);
/// returns its status before (none when it had none). `tasks` are the project's working tasks (for dependencies),
/// `archived(id)` whether the archive has a task, `foreign` another project's task a dependency names, `agent` who runs
/// it, `stamp` the time.
///
/// # Errors
/// A skip as a duplicate of the task itself, a command that doesn't apply to the task's kind, a guard that refuses it,
/// or a note it words that is too long; the message says why.
#[allow(clippy::too_many_arguments)] // reason: the task, its project and the command, as the Python change_status takes them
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
) -> Result<Option<String>> {
    let command = change.command();
    let id = task.id().unwrap_or_default().to_string();
    let current = task.status().map(String::from);
    let kind = task.kind(vocab).unwrap_or(Kind::Todo);
    // The questions an unblock answers, read before going back to to do clears them
    let asked: Vec<Question> = task.questions().cloned().collect();
    if change.duplicate_of().is_some_and(|d| d.as_str() == id) {
        return Err(usage(format!("{id} can't be a duplicate of itself")));
    }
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
    apply(
        task,
        change,
        kind,
        status,
        vocab,
        agent,
        stamp,
        current.as_deref(),
        &asked,
    )?;
    Ok(current)
}

/// Record the command on the task, in the order the Python atm does (it shapes the key order in `tasks.json`).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // reason: one branch per command, as the Python _apply has them
fn apply(
    task: &mut Task,
    change: &StatusCommand,
    old: Kind,
    status: Option<&str>,
    vocab: &Vocabulary,
    agent: Option<&Actor>,
    stamp: Instant,
    current: Option<&str>,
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
        return Ok(());
    }

    let status = if command.decision().is_some() && status.is_none() {
        // It stays in its review status (a project may have several)
        current.unwrap_or_default().to_string()
    } else {
        vocab.status_for(new, status)?
    };
    task.set_status(&status);
    task.touch(agent, stamp);
    let name = agent.map(ToString::to_string);
    let named = name.as_deref().filter(|a| !a.is_empty());

    match change {
        StatusCommand::Block { on, cause } => {
            // Who started it stays visible while it waits; unblock returns it to to-do and clears the attempt
            task.block(on.as_str(), &cause.questions, stamp);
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
            task.decide_review(command.decision().unwrap_or_default(), stamp);
            let text =
                worded(note.map_or_else(|| "Approved".to_string(), |n| format!("Approved: {n}")))?;
            task.add_note(NoteKind::Note, &text, agent, stamp);
        }
        StatusCommand::RequestChanges { .. } | StatusCommand::Reject { .. } => {
            task.decide_review(command.decision().unwrap_or_default(), stamp);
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
                change.duplicate_of().map(TaskId::as_str),
            );
            let text = worded(format!(
                "Skipped: {}",
                reason.map_or("None", NoteText::as_str)
            ))?;
            task.add_note(NoteKind::Note, &text, agent, stamp);
        }
        StatusCommand::Start => {
            task.start(stamp, named);
        }
        StatusCommand::Done { commit, .. } => {
            task.complete(stamp, named, commit.as_ref().map(Commit::as_str));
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
        StatusCommand::Fail { .. }
        | StatusCommand::Release { .. }
        | StatusCommand::Drop { .. }
        | StatusCommand::Unblock { .. }
        | StatusCommand::Reopen { .. } => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod test_support {
    use super::{BlockCause, BlockedOn, Command, NoteText, SkipResolution, StatusCommand};

    /// `command` as a test runs it with nothing given: a decision that isn't approved with a reason, a block on the
    /// user with one, as each needs.
    pub(crate) fn plain(command: Command) -> StatusCommand {
        let why = || NoteText::try_from("why").unwrap();
        match command {
            Command::Start => StatusCommand::Start,
            Command::Review => StatusCommand::Review { note: None },
            Command::Done => StatusCommand::Done {
                note: None,
                commit: None,
            },
            Command::Fail => StatusCommand::Fail { reason: None },
            Command::Release => StatusCommand::Release { handoff: None },
            Command::Approve => StatusCommand::Approve { note: None },
            Command::RequestChanges => StatusCommand::RequestChanges { reason: why() },
            Command::Reject => StatusCommand::Reject { reason: why() },
            Command::Drop => StatusCommand::Drop { handoff: None },
            Command::Block => StatusCommand::Block {
                on: BlockedOn::User,
                cause: BlockCause::new(Vec::new(), Some(why())).unwrap(),
            },
            Command::Unblock => StatusCommand::Unblock {
                answers: Vec::new(),
                handoff: None,
            },
            Command::Reopen => StatusCommand::Reopen { reason: None },
            Command::Skip => StatusCommand::Skip {
                resolution: SkipResolution::WontDo,
                reason: None,
            },
        }
    }
}
