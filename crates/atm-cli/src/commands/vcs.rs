//! `atm vcs`: version control: commit, pr, pushed, repository.

use atm_common::PathText;
use atm_common::quote::quoted;
use atm_common::{Error, Instant, ProjectPath, Result};
use atm_lib::code::{
    commit_task, folder_changes, get_repository, record_commit, record_merge, record_pr,
    repository_paths, set_repository,
};
use atm_lib::maintenance::{HookState, RewriteHook};
use atm_lib::reviews::{HistoryEdit, RewriteRecording, record_hook_rewrite};
use clap::Subcommand;
use serde::Serialize;

use super::{Context, WorkingFolder, joined, print_json};

/// The version-control commands.
#[derive(Debug, Subcommand)]
pub enum VcsCommand {
    /// Commit exactly the named files plus tasks.json, and record the commit.
    Commit {
        /// The task ID
        task_id: String,
        /// A file the task changed (repeatable)
        #[arg(long)]
        file: Vec<String>,
        /// Every change under a folder (repeatable)
        #[arg(long = "dir")]
        dir: Vec<String>,
        /// The commit message
        #[arg(long)]
        message: Option<String>,
        /// Record this existing commit instead
        #[arg(long)]
        record: Option<String>,
        /// Who you are
        #[arg(long)]
        agent: Option<String>,
    },
    /// Record the PR that contains the tasks.
    Pr {
        /// Task IDs
        #[arg(required = true, value_name = "IDS")]
        ids: Vec<String>,
        /// The PR number
        #[arg(long)]
        number: Option<i64>,
        /// The PR's URL
        #[arg(long)]
        url: Option<String>,
        /// Who you are
        #[arg(long)]
        agent: Option<String>,
    },
    /// Record that a PR was merged, on the tasks it contains; without --pr, a direct push to the base branch. Either
    /// way, the keys of tasks now on the base branch become final.
    Pushed {
        /// The PR number (none: a direct push)
        #[arg(long)]
        pr: Option<i64>,
        /// When it was merged (ISO 8601 UTC)
        #[arg(long)]
        at: Option<String>,
        /// Who you are
        #[arg(long)]
        agent: Option<String>,
    },
    /// Record a history rewrite the VCS's rewrite hook reports (git's post-rewrite: its old and new commit pairs on
    /// standard input), so review comments on the old commits follow them. Run by the hook `atm db init` installs.
    Rewritten {
        /// What rewrote history: amend or rebase
        #[arg(value_parser = ["amend", "rebase"])]
        edit: String,
    },
    /// Install a git hook atm uses (`atm db init` installs them).
    Hooks {
        #[command(subcommand)]
        command: HooksCommand,
    },
    /// Print or set the repository's web address.
    Repository {
        /// An http(s) URL or git remote
        url: Option<String>,
        /// Move recorded PR links from this address
        #[arg(long = "from")]
        old: Option<String>,
        /// Who you are
        #[arg(long)]
        agent: Option<String>,
    },
}

/// `atm vcs hooks`: the git hooks atm installs.
#[derive(Debug, Subcommand)]
pub enum HooksCommand {
    /// Install the hook again: rewrite (git's post-rewrite, so review comments follow amends and rebases).
    Install {
        /// The hook: rewrite
        #[arg(value_parser = ["rewrite"])]
        hook: String,
    },
}

/// What installing the rewrite hook did, in a line (none when it was current already).
pub(super) fn rewrite_hook_line(hook: &RewriteHook) -> Option<String> {
    let path = hook.folder.join("post-rewrite").shown();
    let committed = if hook.committed {
        " It is in the repository's hooks folder: commit it for everyone, or leave it out."
    } else {
        ""
    };
    let line = match hook.state {
        HookState::Current => return None,
        HookState::Missing => format!(
            "Installed the rewrite hook ({path}): review comments follow amends and rebases.{committed}"
        ),
        HookState::Outdated => format!("Brought the rewrite hook up to date ({path}).{committed}"),
        HookState::Other => format!(
            "Installed the rewrite hook ({path}): the hook there before is kept as post-rewrite.before-atm and runs first.{committed}"
        ),
        HookState::OtherWithPrevious => format!(
            "Left the rewrite hook out: {path} is another hook, and post-rewrite.before-atm is taken. Once one of them is gone, `atm vcs hooks install rewrite` installs it."
        ),
    };
    Some(line)
}

/// A required option, missing: as Click words it.
fn missing(option: &str) -> Error {
    Error::Invalid(format!("Missing option '{option}'."))
}

/// `--at`'s time, when a PR was merged, or why it isn't one
fn merge_time(text: &str) -> Result<Instant> {
    Instant::parse(text).ok_or_else(|| {
        Error::Invalid(format!(
            "--at needs a time like 2026-10-24T18:00:00Z, not {}",
            quoted(text)
        ))
    })
}

fn dry_run(folder: &mut WorkingFolder, parts: &[String]) {
    say!(folder, "[dry-run] would run: {}", parts.join(" "));
}

/// `--flag value` for each value given.
fn flags(parts: &mut Vec<String>, flag: &str, values: &[&String]) {
    parts.extend(
        values
            .iter()
            .filter(|v| !v.is_empty())
            .map(|v| format!("--{flag} {v}")),
    );
}

/// Run a version-control command in `folder`.
///
/// # Errors
/// What atm-lib or git refuses.
#[allow(clippy::too_many_lines)] // reason: one arm per command
pub fn run(command: VcsCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        VcsCommand::Commit {
            task_id,
            file,
            dir,
            message,
            record,
            agent,
        } => {
            if ctx.dry_run {
                let mut parts = vec![format!("atm vcs commit {task_id}")];
                flags(&mut parts, "file", &file.iter().collect::<Vec<_>>());
                flags(&mut parts, "dir", &dir.iter().collect::<Vec<_>>());
                flags(&mut parts, "message", &message.iter().collect::<Vec<_>>());
                flags(&mut parts, "record", &record.iter().collect::<Vec<_>>());
                flags(&mut parts, "agent", &agent.iter().collect::<Vec<_>>());
                dry_run(folder, &parts);
                return Ok(());
            }
            let cwd = folder.path();
            let project = folder.project_as(agent.as_deref())?;
            // A key, an earlier prefix, an alias or a UUID (ADR-007 §5)
            let task_id = project.resolve_task(&task_id)?;
            let vcs = project.vcs();
            let vcs = vcs.as_ref();
            if let Some(rev) = record {
                if !file.is_empty() || !dir.is_empty() || message.is_some() {
                    return Err(Error::Invalid(
                        "--record records an existing commit: no --file, --dir or --message".into(),
                    ));
                }
                let recorded = record_commit(project, vcs, &task_id, &rev)?;
                if ctx.json {
                    print_json(&recorded);
                } else {
                    for line in recorded.lines() {
                        say!(project, "{line}");
                    }
                }
                return Ok(());
            }
            let mut files = repository_paths(vcs, &file, cwd)?;
            if !dir.is_empty() {
                for f in folder_changes(project, vcs, &task_id, &dir, cwd)? {
                    if !files.contains(&f) {
                        files.push(f);
                    }
                }
            }
            let made = commit_task(project, vcs, &task_id, &files, message.as_deref())?;
            if ctx.json {
                print_json(&made);
                return Ok(());
            }
            say!(folder, "{}", made.line());
            let files: Vec<&str> = made.files.iter().map(ProjectPath::as_str).collect();
            say!(folder, "  {}", files.join(", "));
        }
        VcsCommand::Pr {
            ids,
            number,
            url,
            agent,
        } => {
            let number = number.ok_or_else(|| missing("--number"))?;
            let url = url.ok_or_else(|| missing("--url"))?;
            if ctx.dry_run {
                let mut parts = vec![format!(
                    "atm vcs pr {} --number {number} --url {url}",
                    ids.join(" ")
                )];
                flags(&mut parts, "agent", &agent.iter().collect::<Vec<_>>());
                dry_run(folder, &parts);
                return Ok(());
            }
            let project = folder.project_as(agent.as_deref())?;
            let ids = project.resolve_tasks(&ids)?;
            let recorded = record_pr(project, &ids, number, &url)?;
            if ctx.json {
                print_json(&PullRequestRecord {
                    tasks: &recorded,
                    pr: PullRequestLink { number, url: &url },
                });
            } else {
                say!(
                    folder,
                    "{}: in PR #{number} ({url})",
                    joined(&recorded, ", ")
                );
            }
        }
        VcsCommand::Pushed {
            pr: None,
            at,
            agent,
        } => {
            // A direct push: nothing to record on the tasks. It made keys final before ADR-009 (ATM-623); keys are
            // plain from creation now, so it changes nothing, and stays for skills installed before
            let _ = agent;
            if at.is_some() {
                return Err(Error::Invalid(
                    "--at is when a PR was merged: give --pr too".into(),
                ));
            }
            if ctx.dry_run {
                dry_run(folder, &["atm vcs pushed".to_string()]);
                return Ok(());
            }
            folder.project()?;
            if ctx.json {
                print_json(&PushRecord { tasks: Vec::new() });
            } else {
                say!(
                    folder,
                    "Nothing to record without --pr: a direct push changes no task."
                );
            }
        }
        VcsCommand::Pushed {
            pr: Some(pr),
            at,
            agent,
        } => {
            if ctx.dry_run {
                let mut parts = vec![format!("atm vcs pushed --pr {pr}")];
                flags(&mut parts, "at", &at.iter().collect::<Vec<_>>());
                flags(&mut parts, "agent", &agent.iter().collect::<Vec<_>>());
                dry_run(folder, &parts);
                return Ok(());
            }
            let at = at.as_deref().map(merge_time).transpose()?;
            let result = record_merge(folder.project_as(agent.as_deref())?, pr, at)?;
            if ctx.json {
                print_json(&result);
                return Ok(());
            }
            if result.tasks.is_empty() {
                say!(folder, "PR #{pr}: already recorded as merged");
            } else {
                say!(folder, "PR #{pr} merged: {}", joined(&result.tasks, ", "));
            }
            for release in &result.released {
                say!(folder, "Released {release}: all its tasks are merged.");
            }
            for pending in &result.pending {
                let verb = if pending.waiting.len() == 1 {
                    "is"
                } else {
                    "are"
                };
                say!(
                    folder,
                    "{} stays planned: {} {verb} not merged yet.",
                    pending.release,
                    joined(&pending.waiting, ", ")
                );
            }
        }
        VcsCommand::Rewritten { edit } => {
            if ctx.dry_run {
                dry_run(folder, &[format!("atm vcs rewritten {edit}")]);
                return Ok(());
            }
            let edit = if edit == "amend" {
                HistoryEdit::Amend
            } else {
                HistoryEdit::Rebase
            };
            let input = folder.input().to_owned();
            let recorded = record_hook_rewrite(folder.project()?, edit, &input)?;
            if ctx.json {
                print_json(&recorded);
                return Ok(());
            }
            match recorded {
                None => say!(folder, "Nothing rewritten: the hook named no commit."),
                Some(r) if r.applied.recording == RewriteRecording::AlreadyRecorded => {
                    say!(folder, "Rewrite {} already recorded.", r.rewrite.as_str());
                }
                Some(r) => say!(
                    folder,
                    "Recorded rewrite {}: {} commit{}, {} comment{} moved.",
                    r.rewrite.as_str(),
                    r.pairs,
                    if r.pairs == 1 { "" } else { "s" },
                    r.applied.moved,
                    if r.applied.moved == 1 { "" } else { "s" }
                ),
            }
        }
        VcsCommand::Hooks {
            command: HooksCommand::Install { hook },
        } => {
            if ctx.dry_run {
                dry_run(folder, &[format!("atm vcs hooks install {hook}")]);
                return Ok(());
            }
            let installed = folder
                .project()?
                .store_maintenance()
                .ok_or_else(|| {
                    Error::Invalid("this project's store has no working copy to hook".into())
                })?
                .install_rewrite_hook()?;
            if ctx.json {
                print_json(&installed);
                return Ok(());
            }
            match installed {
                None => say!(
                    folder,
                    "Not in a git repository: there is no hook to install."
                ),
                Some(hook) => match rewrite_hook_line(&hook) {
                    Some(line) => say!(folder, "{line}"),
                    None => say!(
                        folder,
                        "The rewrite hook is installed already ({}).",
                        hook.folder.join("post-rewrite").shown()
                    ),
                },
            }
        }
        VcsCommand::Repository { url, old, agent } => {
            if ctx.dry_run {
                let mut parts = vec!["atm vcs repository".to_string()];
                parts.extend(url.iter().filter(|u| !u.is_empty()).cloned());
                flags(&mut parts, "from", &old.iter().collect::<Vec<_>>());
                flags(&mut parts, "agent", &agent.iter().collect::<Vec<_>>());
                dry_run(folder, &parts);
                return Ok(());
            }
            let project = folder.project_as(agent.as_deref())?;
            let Some(url) = url else {
                if let Some(old) = old {
                    return Err(Error::Invalid(format!(
                        "unexpected argument '{old}' (atm vcs repository URL)"
                    )));
                }
                let current = get_repository(project)?;
                if ctx.json {
                    print_json(&RepositoryAddress {
                        repository: &current,
                    });
                } else if let Some(current) = current {
                    say!(project, "{current}");
                } else {
                    say!(
                        project,
                        "No repository address yet. Set it with `atm vcs repository <url>` (a git remote works too)."
                    );
                }
                return Ok(());
            };
            let result = set_repository(project, &url, old.as_deref())?;
            let moved = result.moved_links;
            if ctx.json {
                print_json(&RepositoryChange {
                    repository: &result.repository,
                    moved_links: moved,
                });
            } else {
                let links = if moved > 0 {
                    format!(
                        " ({moved} PR link{} moved from {})",
                        if moved == 1 { "" } else { "s" },
                        result.previous.as_deref().unwrap_or("None")
                    )
                } else {
                    String::new()
                };
                say!(
                    project,
                    "Repository address set: {}{links}",
                    result.repository
                );
            }
        }
    }
    Ok(())
}

/// `atm vcs pr --json`: the tasks recorded in the pull request, and it.
#[derive(Serialize)]
struct PullRequestRecord<'a, T, N> {
    tasks: &'a T,
    pr: PullRequestLink<'a, N>,
}

/// A pull request as `atm vcs pr` names it.
#[derive(Serialize)]
struct PullRequestLink<'a, N> {
    number: N,
    url: &'a str,
}

/// `atm vcs pushed --json` without a pull request: no task recorded.
#[derive(Serialize)]
struct PushRecord {
    tasks: Vec<String>,
}

/// `atm vcs repository --json`: the project's repository address, if it has one.
#[derive(Serialize)]
struct RepositoryAddress<'a, T> {
    repository: &'a T,
}

/// `atm vcs repository URL --json`: the address set, and how many PR links moved to it.
#[derive(Serialize)]
struct RepositoryChange<'a, T, N> {
    repository: &'a T,
    moved_links: N,
}

#[cfg(test)]
mod tests;
