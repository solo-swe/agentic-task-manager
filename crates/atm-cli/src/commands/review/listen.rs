use clap::Subcommand;

use super::WaitTimeout;
use super::{
    Context, Error, Result, WorkingFolder, print_json, reference, reviews_reached, summary_line,
};

/// The commands that listen to the reviews (in `atm review`'s list, ATM-711).
#[derive(Debug, Subcommand)]
pub enum ListenCommand {
    /// Wait until a reviewer submits on a review (or decides it): what happened, and the comments added meanwhile.
    /// Exit code 3 when the time is up first.
    Wait {
        review: String,
        #[arg(long = "for", default_value = "submitted", value_parser = ["submitted", "decision"])]
        until: String,
        #[arg(long, default_value = "2h")]
        timeout: String,
        #[arg(long)]
        agent: Option<String>,
    },
    /// The agent's one watch for its session: each comment someone else (a person or another agent) adds about the
    /// agent's work, from any review, as it is added (a JSON object a line with --json), until the time is up. Names
    /// no review and no task.
    Watch {
        #[arg(long, default_value = "8h")]
        timeout: String,
        #[arg(long)]
        once: bool,
        #[arg(long)]
        since: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// What you haven't read about your work in the reviews (ATM-708): each comment by someone else and decision since
    /// you last read them, as a watch prints them (a JSON object a line with --json), oldest first; read from then on.
    /// A watch with --once counts as read; one that runs on doesn't (its lines may never be read).
    Inbox {
        #[arg(long)]
        peek: bool,
        #[arg(long, conflicts_with = "peek")]
        hook: bool,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Take a review over (ATM-1156): you answer it from now on (its rounds, its comments), whoever opened it. Its
    /// worker is told, at once if it still listens; your watch starts it where theirs was. Taking a task takes its
    /// open reviews the same way.
    Adopt {
        #[arg(required_unless_present = "orphaned")]
        review: Option<String>,
        #[arg(long, conflicts_with = "review")]
        orphaned: bool,
        #[arg(long)]
        agent: Option<String>,
    },
}

#[allow(clippy::too_many_lines, reason = "one arm per command")]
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
            reviews_reached(folder)?;
            let project = folder.project_as(agent.as_deref())?;
            let what = review.as_deref().unwrap_or("the orphaned reviews");
            if let Some(review) = &review {
                atm_lib::reviews::store(project)?.review(&reference(review))?;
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

pub(super) fn since_time(text: &str) -> Result<atm_common::Instant> {
    atm_common::Instant::parse(text).ok_or_else(|| {
        Error::Invalid(format!(
            "--since needs a time like 2026-10-24T18:00:00Z, not {text}"
        ))
    })
}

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
    std::time::Duration::try_from_secs_f64(seconds).map_err(|_| bad())
}

#[cfg(test)]
mod tests;
