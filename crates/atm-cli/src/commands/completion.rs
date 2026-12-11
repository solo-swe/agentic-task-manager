//! Shell completion (T-451; the Python atm's `cli/main.py` completers): `clap_complete`'s dynamic completion, with
//! atm's own values (task IDs with their names, sprints, releases, components, statuses, types, priorities, the targets
//! of `task state`, docs topics, harnesses), read through atm-lib in the folder the shell is in. Completion never fails
//! loudly: outside a project, or with a task file atm can't read, it completes nothing. `atm completion <shell>`
//! prints the line that turns it on.

use atm_common::Vocabulary;
use atm_lib::query::{Filters, task_views};
use clap_complete::engine::{ArgValueCandidates, CompletionCandidate};

use super::WorkingFolder;

/// The targets of `atm task state`, with what each runs.
const STATE_TARGETS: [(&str, &str); 6] = [
    ("in_progress", "start"),
    ("in_review", "review"),
    ("done", "done"),
    (
        "todo",
        "back to to do: fail, release, drop (rejected), unblock or reopen",
    ),
    ("blocked", "block"),
    ("skipped", "skip"),
];

/// What an argument completes to in a folder: (value, its help) each.
type Values = fn(&mut WorkingFolder) -> Vec<(String, String)>;

fn with_vocabulary(
    folder: &mut WorkingFolder,
    pick: fn(&Vocabulary) -> Vec<(String, String)>,
) -> Vec<(String, String)> {
    folder
        .project()
        .ok()
        .and_then(|p| p.store().vocabulary().ok().map(pick))
        .unwrap_or_default()
}

fn task_ids(folder: &mut WorkingFolder) -> Vec<(String, String)> {
    let Ok(project) = folder.project() else {
        return Vec::new();
    };
    task_views(project, &Filters::default())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| {
            let name = v.task.name().unwrap_or_default().to_string();
            Some((v.id()?.to_string(), name))
        })
        .collect()
}

fn sprints(folder: &mut WorkingFolder) -> Vec<(String, String)> {
    with_vocabulary(folder, |v| {
        v.sprints
            .iter()
            .filter(|s| s.state() != atm_common::SprintState::Closed)
            .map(|s| {
                let help = s
                    .goal()
                    .filter(|goal| !goal.is_empty())
                    .unwrap_or(s.state().name());
                (s.id().to_string(), help.to_string())
            })
            .collect()
    })
}

fn releases(folder: &mut WorkingFolder) -> Vec<(String, String)> {
    with_vocabulary(folder, |v| {
        v.releases
            .iter()
            .map(|r| {
                let help = r
                    .name()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(r.state().name());
                (r.id().to_string(), help.to_string())
            })
            .collect()
    })
}

fn components(folder: &mut WorkingFolder) -> Vec<(String, String)> {
    with_vocabulary(folder, |v| {
        v.components
            .iter()
            .map(|c| {
                (
                    c.id().to_string(),
                    c.label().unwrap_or_default().to_string(),
                )
            })
            .collect()
    })
}

fn statuses(folder: &mut WorkingFolder) -> Vec<(String, String)> {
    with_vocabulary(folder, |v| {
        v.statuses
            .iter()
            .map(|s| (s.id.to_string(), s.label.clone()))
            .collect()
    })
}

fn types(folder: &mut WorkingFolder) -> Vec<(String, String)> {
    with_vocabulary(folder, |v| {
        v.types
            .iter()
            .map(|t| (t.id.to_string(), t.label.clone()))
            .collect()
    })
}

fn priorities(folder: &mut WorkingFolder) -> Vec<(String, String)> {
    with_vocabulary(folder, |v| {
        v.priorities
            .iter()
            .map(|p| (p.id.to_string(), p.label.clone()))
            .collect()
    })
}

fn state_targets(_: &mut WorkingFolder) -> Vec<(String, String)> {
    STATE_TARGETS
        .iter()
        .map(|(v, h)| ((*v).to_string(), (*h).to_string()))
        .collect()
}

fn topics(_: &mut WorkingFolder) -> Vec<(String, String)> {
    super::meta::AGENT_DOCS
        .iter()
        .map(|(name, summary, _)| ((*name).to_string(), (*summary).to_string()))
        .collect()
}

fn harnesses(_: &mut WorkingFolder) -> Vec<(String, String)> {
    atm_lib::agents::harness_ids()
        .into_iter()
        .map(|(id, label)| (id.to_string(), label.to_string()))
        .collect()
}

/// The completer of an argument of the command at `path` (`"task state"`), if atm completes it: by the command and
/// the argument, else by the argument wherever it is.
fn values_for(path: &str, arg: &str) -> Option<Values> {
    let specific: Option<Values> = match (path, arg) {
        ("task state", "next_state") => Some(state_targets),
        // Archived tasks, which the task list doesn't hold
        ("db unarchive", "ids") => return None,
        ("sprint edit" | "sprint start" | "sprint close" | "sprint delete", "name")
        | ("sprint close", "carry_to")
        | ("sprint delete", "move_to")
        | ("sprint move", "to") => Some(sprints),
        ("release edit" | "release archive" | "release notes", "release_id") => Some(releases),
        ("component edit", "component_id") => Some(components),
        ("docs", "topic") => Some(topics),
        ("agents install" | "agents uninstall", "harness") => Some(harnesses),
        _ => None,
    };
    specific.or(match arg {
        "task_id" | "task_ids" | "ids" => Some(task_ids),
        "sprint" => Some(sprints),
        "release" => Some(releases),
        "component" => Some(components),
        "status" => Some(statuses),
        "type_" => Some(types),
        "priority" => Some(priorities),
        _ => None,
    })
}

/// `values` in the folder the shell is in, as completion candidates; nothing on any error (completion must never break
/// the shell).
fn candidates(values: Values) -> Vec<CompletionCandidate> {
    std::env::current_dir()
        .ok()
        .map(|cwd| candidates_in(values, &mut WorkingFolder::new(&cwd)))
        .unwrap_or_default()
}

/// `values` in `folder`, as completion candidates, each with its help when it has some; nothing when they fail.
fn candidates_in(values: Values, folder: &mut WorkingFolder) -> Vec<CompletionCandidate> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| values(folder)))
        .unwrap_or_default()
        .into_iter()
        .map(|(value, help)| {
            let candidate = CompletionCandidate::new(value);
            if help.is_empty() {
                candidate
            } else {
                candidate.help(Some(help.into()))
            }
        })
        .collect()
}

/// The command at `path` and its subcommands, with atm's completers on their arguments, and no `help` subcommand in
/// any group (`atm help` is atm's own).
#[must_use]
pub fn settle(command: clap::Command, path: &str) -> clap::Command {
    let ids: Vec<String> = command
        .get_arguments()
        .map(|a| a.get_id().to_string())
        .collect();
    // `mut_arg` moves the argument it changes to the end: positionals keep their places by an explicit index
    let positionals: Vec<String> = command
        .get_positionals()
        .map(|a| a.get_id().to_string())
        .collect();
    let mut command = command.disable_help_subcommand(true);
    for (at, id) in positionals.into_iter().enumerate() {
        command = command.mut_arg(id, |a| a.index(at + 1));
    }
    for id in ids {
        if let Some(values) = values_for(path, &id) {
            command = command.mut_arg(id, |a| {
                a.add(ArgValueCandidates::new(move || candidates(values)))
            });
        }
    }
    let names: Vec<String> = command
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();
    for name in names {
        let sub_path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path} {name}")
        };
        command = command.mut_subcommand(name, |s| settle(s, &sub_path));
    }
    command
}

/// A shell atm completes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
    Powershell,
}

impl Shell {
    /// `atm completion <shell>`: the line to add to its startup file.
    #[must_use]
    pub fn activation(self) -> &'static str {
        match self {
            Self::Bash => "source <(COMPLETE=bash atm)",
            Self::Zsh => "source <(COMPLETE=zsh atm)",
            Self::Fish => "COMPLETE=fish atm | source",
            Self::Powershell => {
                "$env:COMPLETE = \"powershell\"; atm | Out-String | Invoke-Expression; Remove-Item Env:\\COMPLETE"
            }
        }
    }
}

#[cfg(test)]
mod tests;
