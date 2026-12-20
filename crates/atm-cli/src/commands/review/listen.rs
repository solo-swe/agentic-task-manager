//! Listening to the reviews: `wait`, `watch` and `inbox` (with Claude Code's hook).

use clap::Subcommand;

use super::WaitTimeout;
use super::{Context, Error, Result, WorkingFolder, print_json, reference, summary_line};

/// The commands that listen to the reviews (in `atm review`'s list, ATM-711).
#[derive(Debug, Subcommand)]
pub enum ListenCommand {
    /// Wait until a reviewer submits on a review (or decides it): what happened, and the comments added meanwhile.
    /// Exit code 3 when the time is up first.
    Wait {
        /// The review (CR-7)
        review: String,
        /// What to wait for: submitted (a decision, or a comment on the whole) or decision
        #[arg(long = "for", default_value = "submitted", value_parser = ["submitted", "decision"])]
        until: String,
        /// How long at most: 90s, 30m, 2h (seconds without a unit)
        #[arg(long, default_value = "2h")]
        timeout: String,
        /// Who waits (their own comments aren't news)
        #[arg(long)]
        agent: Option<String>,
    },
    /// The agent's one watch for its session: each person's comment about the agent's work, from any review, as it is
    /// added (a JSON object a line with --json), until the time is up. Names no review and no task.
    Watch {
        /// How long at most: 90s, 30m, 8h (seconds without a unit)
        #[arg(long, default_value = "8h")]
        timeout: String,
        /// Stop once something was told (exit code 3 if nothing was, at the time up)
        #[arg(long)]
        once: bool,
        /// Tell what came since this time (2026-10-24T18:00:00Z), whatever the last watch told
        #[arg(long)]
        since: Option<String>,
        /// Who watches
        #[arg(long)]
        agent: Option<String>,
    },
    /// What you haven't read about your work in the reviews (ATM-708): each person's comment and decision since you
    /// last read them, as a watch prints them (a JSON object a line with --json), oldest first; read from then on. A
    /// watch with --once counts as read; one that runs on doesn't (its lines may never be read).
    Inbox {
        /// Only look: leave them unread
        #[arg(long)]
        peek: bool,
        /// Run as Claude Code's hook (`atm agents hooks install`): its input on stdin, its answer on stdout
        #[arg(long, conflicts_with = "peek")]
        hook: bool,
        /// Whose inbox
        #[arg(long)]
        agent: Option<String>,
    },
    /// Take a review over (ATM-1156): you answer it from now on (its rounds, its comments), whoever opened it. Its
    /// worker is told, at once if it still listens; your watch starts it where theirs was. Taking a task takes its
    /// open reviews the same way.
    Adopt {
        /// The review (CR-7)
        #[arg(required_unless_present = "orphaned")]
        review: Option<String>,
        /// Every open review no one listens to whose tasks no one else holds
        #[arg(long, conflicts_with = "review")]
        orphaned: bool,
        /// Who takes it
        #[arg(long)]
        agent: Option<String>,
    },
}

/// Run a command that listens to the reviews, in `folder`; Claude Code's hook in the folder its input names.
///
/// # Errors
/// What the review's rules or atm-lib refuse, and a project or review that can't be read.
#[allow(clippy::too_many_lines)] // reason: one arm per command
pub(super) fn run(command: ListenCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    match command {
        ListenCommand::Wait {
            review,
            until,
            timeout,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            let me = project.review_actor();
            let until = if until == "decision" {
                atm_lib::review_listen::WaitFor::Decision
            } else {
                atm_lib::review_listen::WaitFor::Submitted
            };
            let waited = atm_lib::review_listen::wait(
                project,
                &reference(&review),
                until,
                duration_of(&timeout)?,
                &me,
            )?;
            let Some(waited) = waited else {
                if ctx.json {
                    print_json(&WaitTimeout {
                        review: &review,
                        timed_out: true,
                    });
                } else {
                    say!(project, "{review}: nothing yet (the time is up)");
                }
                return Ok(3);
            };
            if ctx.json {
                print_json(&waited);
            } else {
                say!(project, "{}", summary_line(&waited.review));
                for heard in &waited.comments {
                    say!(project, "  {}", heard.line());
                }
            }
            Ok(0)
        }
        ListenCommand::Watch {
            timeout,
            once,
            since,
            agent,
        } => {
            let project: &atm_lib::Project = folder.project_as(agent.as_deref())?;
            let me = project.review_actor();
            let mut ready = || esay!(project, "Watching the reviews for {me}'s work.");
            let mut emit = |heard: atm_lib::review_listen::ReviewEvent| {
                if ctx.json {
                    // One object a line, exactly, as print_json prints (I30): a reader takes each as it comes
                    crate::output::out(&atm_common::json_text::to_json_line(&heard));
                } else {
                    say!(project, "{}", heard.line());
                }
            };
            let timeout = duration_of(&timeout)?;
            let since = since.as_deref().map(since_time).transpose()?;
            let told = atm_lib::review_listen::watch(
                project,
                &me,
                timeout,
                &atm_lib::review_listen::WatchOptions { once, since },
                &mut ready,
                &mut emit,
            )?;
            // --once with nothing told by the time up: exit code 3, as `atm review wait` (ATM-624)
            Ok(if once && told == 0 { 3 } else { 0 })
        }
        ListenCommand::Inbox {
            peek: _,
            hook: true,
            agent,
        } => Ok(hook_inbox(folder, agent.as_deref())),
        ListenCommand::Inbox {
            peek,
            hook: false,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            let me = project.review_actor();
            let unread = atm_lib::review_listen::inbox(project, &me, !peek)?;
            if ctx.json {
                for event in &unread {
                    // One object a line, as the watch prints them (I30)
                    crate::output::out(&atm_common::json_text::to_json_line(event));
                }
            } else if unread.is_empty() {
                say!(project, "Nothing unread about your work.");
            } else {
                for event in &unread {
                    say!(project, "{}", event.line());
                }
            }
            Ok(0)
        }
        ListenCommand::Adopt {
            review,
            orphaned,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            let what = review.as_deref().unwrap_or("the orphaned reviews");
            if let Some(review) = &review {
                // Found first, so a dry run refuses an unknown one as the real run does
                atm_lib::reviews::store(project)?.get_review(&reference(review))?;
            }
            if ctx.dry(&format!("adopt {what}")) {
                return Ok(0);
            }
            let adopted = match &review {
                Some(review) => vec![atm_lib::reviews::adopt(project, &reference(review))?],
                None if orphaned => atm_lib::reviews::adopt_orphaned(project)?,
                None => return Err(Error::Invalid("adopt CR-7, or --orphaned".into())),
            };
            if ctx.json {
                print_json(&adopted);
            } else if adopted.is_empty() {
                say!(project, "No open review is left with no one listening.");
            } else {
                for adoption in &adopted {
                    say!(project, "{}", adoption_line(adoption));
                }
            }
            Ok(0)
        }
    }
}

/// `CR-7 is yours now (taken over from claude:1, who still listens: told now)`.
pub(super) fn adoption_line(adoption: &atm_lib::reviews::Adoption) -> String {
    use atm_lib::review_listen::ReviewListener;
    let from = match &adoption.from {
        ReviewListener::NoOne => String::new(),
        ReviewListener::Away(who) => {
            format!(" (taken over from {who}, told when it next runs atm)")
        }
        ReviewListener::Watching(who) => {
            format!(" (taken over from {who}, who still listens: told now)")
        }
        ReviewListener::Elsewhere(who) => {
            format!(" (taken over from {who}, not known here: told once the review reaches it)")
        }
        ReviewListener::Person(who) => format!(" (taken over from {who})"),
    };
    format!("{} is yours now{from}", adoption.review)
}

/// `atm review inbox --hook` (ATM-708): Claude Code's hook. Its input on stdin names the session, its folder and the
/// event; the session's unread review events are its answer on stdout, read from then on: context for the agent
/// (`UserPromptSubmit`, `PostToolUse`), or its reply held (`Stop`). Always exit code 0 and nothing printed when there
/// is nothing to say, the input isn't Claude Code's, or the folder holds no project: a hook never stands in the way.
pub(super) fn hook_inbox(here: &WorkingFolder, agent: Option<&str>) -> u8 {
    let input = atm_lib::agent_hooks::HookInput::parse(here.input());
    let Some(event) = input.hook_event_name.as_deref() else {
        return 0;
    };
    if !atm_lib::agent_hooks::HOOK_EVENTS.contains(&event) {
        return 0;
    }
    let folder = input
        .cwd
        .as_deref()
        .map_or_else(|| here.path().to_path_buf(), std::path::PathBuf::from);
    let mut there = here.elsewhere(&folder);
    let (Ok(runtime), Ok(project)) = (here.runtime(), there.project()) else {
        return 0;
    };
    // The session's identity, as its own commands have it: from the input, as a hook's environment may not name it
    let me = match (agent, input.session_id.as_deref()) {
        (Some(agent), _) if !agent.is_empty() => atm_lib::reviews::Actor::from(agent),
        (_, Some(session)) if runtime.environment().var("ATM_AGENT").is_none() => {
            atm_lib::actor::session_identity(runtime, session, &folder)
        }
        _ => atm_lib::actor::agent_identity(runtime, None, &folder),
    };
    let Ok(unread) = atm_lib::review_listen::inbox(project, &me, true) else {
        return 0;
    };
    if let Some(answer) = atm_lib::agent_hooks::hook_answer(event, &unread) {
        crate::output::out(&atm_common::json_text::to_json_line(&answer));
    }
    0
}

/// `--since`'s time, or why it isn't one.
pub(super) fn since_time(text: &str) -> Result<atm_common::Instant> {
    atm_common::Instant::parse(text).ok_or_else(|| {
        Error::Invalid(format!(
            "--since needs a time like 2026-10-24T18:00:00Z, not {text}"
        ))
    })
}

/// `90s`, `30m`, `2h`, or seconds without a unit.
pub(super) fn duration_of(text: &str) -> Result<std::time::Duration> {
    let bad = || {
        Error::Invalid(format!(
            "--timeout takes 90s, 30m, 2h or seconds, not {text}"
        ))
    };
    let (number, unit) = match text.char_indices().last() {
        Some((at, 's' | 'm' | 'h')) => (&text[..at], &text[at..]),
        _ => (text, "s"),
    };
    let n: f64 = number.parse().map_err(|_| bad())?;
    if !n.is_finite() || n <= 0.0 {
        return Err(bad());
    }
    let seconds = n * match unit {
        "m" => 60.0,
        "h" => 3600.0,
        _ => 1.0,
    };
    // A number too large for a Duration (1e20) is refused, never a panic (ATM-666, audit C5)
    std::time::Duration::try_from_secs_f64(seconds).map_err(|_| bad())
}

#[cfg(test)]
mod tests;
