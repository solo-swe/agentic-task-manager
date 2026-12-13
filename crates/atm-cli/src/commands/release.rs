//! `atm release`: releases: list, add, edit, rename, archive, notes, and
//! how they print.

use std::fmt::Write;

use atm_common::quote::quoted;
use atm_common::{Error, FieldChange, Instant, Kind, Release, ReleaseId, ReleaseState, Result};
use atm_lib::releases::{
    Mark, ReleaseDetails, ReleaseEdit, ReleaseNotes, ReleaseOverview, add_release, archive_release,
    edit_release, list_releases, mark_release, release_notes, rename_release,
};
use clap::Subcommand;
use serde::Serialize;

use atm_lib::Project;

use super::{Context, WorkingFolder, date_change, date_option, joined, print_json};

/// What `--name` and `--target` ask of a release (an empty one removes its field).
///
/// # Errors
/// A target that isn't a date.
fn release_edit(name: Option<String>, target: Option<&str>) -> Result<ReleaseEdit> {
    Ok(ReleaseEdit {
        name: FieldChange::of_text(name),
        target: date_change("target", target)?,
    })
}

/// The release commands.
#[derive(Debug, Subcommand)]
pub enum ReleaseCommand {
    /// List releases with their tasks by kind and stage.
    List {
        /// List archived releases too
        #[arg(long)]
        all: bool,
    },
    /// Add a release.
    Add {
        /// The release's ID (letters, digits, '.', '-', '_')
        release_id: String,
        /// Add, edit: a name besides its ID (empty: remove it)
        #[arg(long)]
        name: Option<String>,
        /// Add, edit: the planned date, YYYY-MM-DD
        #[arg(long, value_name = "DATE")]
        target: Option<String>,
        /// Add: give it the tasks of pull request N (repeatable)
        #[arg(long, value_name = "N")]
        pr: Vec<i64>,
        /// Add: it shipped already, at this time (e.g. its PR's merge)
        #[arg(long, value_name = "TIME")]
        released_at: Option<String>,
    },
    /// Edit a release.
    Edit {
        /// The release's ID (letters, digits, '.', '-', '_')
        release_id: String,
        /// Add, edit: a name besides its ID (empty: remove it)
        #[arg(long)]
        name: Option<String>,
        /// Add, edit: the planned date, YYYY-MM-DD
        #[arg(long, value_name = "DATE")]
        target: Option<String>,
        /// It shipped: mark it released, on DATE (YYYY-MM-DD) or today
        #[arg(long, value_name = "DATE", num_args = 0..=1, default_missing_value = "", conflicts_with = "planned")]
        released: Option<String>,
        /// Mark it planned again
        #[arg(long)]
        planned: bool,
        /// With --released: even with tasks still open in it
        #[arg(long)]
        force: bool,
    },
    /// Rename a release's ID: its tasks (archived ones too) and the sprints delivering to it follow.
    Rename {
        /// The release's ID
        release_id: String,
        /// Its new ID (letters, digits, '.', '-', '_')
        new: String,
    },
    /// Archive a release.
    Archive {
        /// The release's ID (letters, digits, '.', '-', '_')
        release_id: String,
    },
    /// Print a Markdown draft of a release's changes.
    Notes {
        /// The release's ID (letters, digits, '.', '-', '_')
        release_id: String,
    },
}

/// `--released-at`'s time, or why it isn't one
fn released_time(text: &str) -> Result<Instant> {
    Instant::parse(text).ok_or_else(|| {
        Error::Invalid(format!(
            "--released-at needs a time like 2026-10-24T18:00:00Z, not {}",
            quoted(text)
        ))
    })
}

fn titled(r: &Release) -> String {
    let mut title = r.id().to_string();
    if let Some(name) = r.name().filter(|n| !n.is_empty()) {
        let _ = write!(title, " “{name}”");
    }
    title
}

/// The releases as a table (docs/cli-output-design.md §4), by version, the planned ones last: ID, name, its state
/// (with the day it was released, or its target), its PR, its tasks, the counts by kind (done first) and what of
/// the done ones isn't merged yet.
fn release_lines(releases: &[ReleaseOverview]) -> Vec<String> {
    use crate::output::{Cell, DIM, Table, kind_style};
    let mut sorted: Vec<&ReleaseOverview> = releases.iter().collect();
    sorted.sort_by(|a, b| {
        let planned = |r: &ReleaseOverview| r.release.release().state() != ReleaseState::Released;
        planned(a).cmp(&planned(b)).then_with(|| {
            version_key(a.release.release().id().as_str())
                .cmp(&version_key(b.release.release().id().as_str()))
        })
    });
    let mut table = Table::new().right(4);
    for listed in sorted {
        let r = listed.release.release();
        let shipped = r.state() == ReleaseState::Released;
        let mut state = r.state().name().to_string();
        if let Some(at) = r.released_at() {
            state = format!("released {}", at.date());
        } else if let Some(target) = r.target() {
            let _ = write!(state, " (target {target})");
        }
        let pr = r
            .pull_request()
            .filter(|p| p.number() != 0)
            .map_or_else(String::new, |p| format!("PR #{}", p.number()));
        // Done first, then the kinds in their order
        let mut kinds: Vec<(Kind, usize)> = listed.by_kind.present().collect();
        kinds.sort_by_key(|(kind, _)| *kind != Kind::Done);
        let mut each: Vec<String> = kinds
            .iter()
            .map(|(kind, n)| format!("{} {n}", kind.as_str()))
            .collect();
        if listed.by_stage.done > 0 {
            each.push(format!("{} not merged", listed.by_stage.done));
        }
        if listed.by_stage.in_pr > 0 {
            each.push(format!("{} in a PR", listed.by_stage.in_pr));
        }
        let tasks = listed.tasks;
        table.row(vec![
            Cell::styled(
                r.id().to_string(),
                if shipped {
                    anstyle::Style::new()
                } else {
                    crate::output::HEADING
                },
            ),
            Cell::new(
                r.name()
                    .filter(|n| !n.is_empty())
                    .map_or_else(String::new, |n| format!("“{n}”")),
            ),
            Cell::styled(
                state,
                if shipped {
                    kind_style(Some(Kind::Done))
                } else {
                    anstyle::Style::new()
                },
            ),
            Cell::styled(pr, DIM),
            Cell::new(format!("{tasks} task{}", if tasks == 1 { "" } else { "s" })),
            Cell::new(each.join(" · ")),
        ]);
    }
    table.lines()
}

/// A release ID's order: its numbers (`0.5.0` before `0.24.0`), then the ID itself; an ID that isn't a version after
/// the versions.
fn version_key(id: &str) -> (Vec<u64>, String) {
    let numbers: Option<Vec<u64>> = id
        .trim_start_matches('v')
        .split(['.', '-'])
        .take(3)
        .map(|part| part.parse().ok())
        .collect();
    (numbers.unwrap_or_else(|| vec![u64::MAX]), id.to_string())
}

/// The draft as Markdown: a heading per type, a line per task; what's not done yet at the end.
/// The release `given` names, to find among the project's: one that can't be a release's ID is none of them, said with
/// the releases there are.
fn release_to_find(project: &Project, given: &str) -> Result<ReleaseId> {
    ReleaseId::parse(given).or_else(|_| {
        let vocab = project.store().vocabulary()?;
        vocab.release_named(given).map(|r| r.id().clone())
    })
}

fn describe_notes(notes: &ReleaseNotes) -> Vec<String> {
    // A field the task lacks shows as `None`
    fn shown<T: ToString>(text: Option<&T>) -> String {
        text.map_or_else(|| "None".into(), ToString::to_string)
    }
    let mut lines = vec![format!("# {}", titled(notes.release.release()))];
    let groups = &notes.draft.groups;
    if groups.is_empty() {
        lines.extend([String::new(), "Nothing done in it yet.".into()]);
    }
    for group in groups {
        lines.extend([
            String::new(),
            format!("## {}", shown(group.label.as_ref())),
            String::new(),
        ]);
        for t in &group.tasks {
            let mut line = format!("- **{}** {}", shown(t.id.as_ref()), shown(t.name.as_ref()));
            if let Some(outcome) = t.outcome.as_deref().filter(|o| !o.is_empty()) {
                let _ = write!(line, ": {outcome}");
            }
            lines.push(line);
        }
    }
    let open = &notes.draft.open;
    if !open.is_empty() {
        lines.extend([String::new(), "## Not done yet".into(), String::new()]);
        lines.extend(open.iter().map(|t| {
            format!(
                "- {} {} ({})",
                shown(t.id.as_ref()),
                shown(t.name.as_ref()),
                shown(t.status.as_ref())
            )
        }));
    }
    lines
}

/// Run a release command in `folder`.
///
/// # Errors
/// What atm-lib refuses, and a task file that can't be read.
#[allow(clippy::too_many_lines)] // reason: one arm per command
pub fn run(command: ReleaseCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        ReleaseCommand::List { all } => {
            let (releases, any) = list_releases(folder.project()?, all)?;
            if ctx.json {
                print_json(&releases);
            } else if releases.is_empty() {
                say!(
                    folder,
                    "{}",
                    if any {
                        "No open releases (--all lists the archived ones)."
                    } else {
                        "No releases yet: atm release add <R>."
                    }
                );
            } else {
                for line in release_lines(&releases) {
                    say!(folder, "{line}");
                }
            }
        }
        ReleaseCommand::Add {
            release_id,
            name,
            target,
            pr,
            released_at,
        } => {
            if ctx.dry_run {
                let mut parts = vec![release_id.clone()];
                if let Some(name) = name.as_deref().filter(|n| !n.is_empty()) {
                    parts.push(format!("--name {name}"));
                }
                if let Some(target) = target.as_deref().filter(|t| !t.is_empty()) {
                    parts.push(format!("--target {target}"));
                }
                parts.extend(pr.iter().map(|n| format!("--pr {n}")));
                if let Some(at) = released_at.as_deref().filter(|t| !t.is_empty()) {
                    parts.push(format!("--released-at {at}"));
                }
                say!(folder, "[dry-run] would add release {}", parts.join(" "));
                return Ok(());
            }
            let released_at = released_at.as_deref().map(released_time).transpose()?;
            let edit = release_edit(name, target.as_deref())?;
            let id = ReleaseId::parse(&release_id)?;
            let added = add_release(folder.project()?, &id, &edit, &pr, released_at)?;
            if ctx.json {
                print_json(&ReleaseAddition {
                    release: ReleaseDetails::of(added.release),
                    tasks: &added.tasks,
                });
                return Ok(());
            }
            let mut line = format!(
                "Added the release “{release_id}” ({})",
                added.release.state().name()
            );
            if !added.tasks.is_empty() {
                let numbers: Vec<String> = pr.iter().map(|n| format!("#{n}")).collect();
                let n = added.tasks.len();
                let _ = write!(
                    line,
                    ", with the {n} task{} of PR{} {}",
                    if n == 1 { "" } else { "s" },
                    if pr.len() > 1 { "s" } else { "" },
                    numbers.join(", ")
                );
            }
            say!(folder, "{line}.");
        }
        ReleaseCommand::Edit {
            release_id,
            name,
            target,
            released,
            planned,
            force,
        } => {
            // Released on the day given, else today
            let released_on = released
                .as_deref()
                .map(|day| Some(day).filter(|d| !d.is_empty()));
            if force && released_on.is_none() {
                return Err(atm_common::Error::Invalid(
                    "--force goes with --released".into(),
                ));
            }
            if ctx.dry_run {
                let mut parts = vec![release_id.clone()];
                if let Some(name) = &name {
                    parts.push(format!("--name {name}"));
                }
                if let Some(target) = &target {
                    parts.push(format!("--target {target}"));
                }
                match released_on {
                    Some(day) => parts.push(format!("--released {}", day.unwrap_or("(today)"))),
                    None if planned => parts.push("--planned".into()),
                    None => {}
                }
                say!(folder, "[dry-run] would edit release {}", parts.join(" "));
                return Ok(());
            }
            let mark = match released_on {
                Some(day) => Some(Mark::Released(
                    day.map(|day| date_option("released", day)).transpose()?,
                )),
                None if planned => Some(Mark::Planned),
                None => None,
            };
            let fields = name.is_some() || target.is_some() || mark.is_none();
            let edit = release_edit(name, target.as_deref())?;
            let project = folder.project()?;
            let release_id = release_to_find(project, &release_id)?;
            // The release as the last change left it: without a mark, the fields are edited
            let (release, changed, marked) = match &mark {
                None => {
                    let (release, changed) = edit_release(project, &release_id, &edit)?;
                    (release, changed, None)
                }
                Some(mark) => {
                    let changed = if fields {
                        edit_release(project, &release_id, &edit)?.1
                    } else {
                        Vec::new()
                    };
                    let marked = mark_release(project, &release_id, mark, force)?;
                    (marked.release.clone(), changed, Some(marked))
                }
            };
            if ctx.json {
                let details = ReleaseDetails::of(release);
                match &marked {
                    Some(m) => print_json(&ReleaseMark {
                        release: details,
                        open: &m.open,
                        unmerged: &m.unmerged,
                    }),
                    None => print_json(&details),
                }
                return Ok(());
            }
            let id = release.id();
            if fields {
                if changed.is_empty() && marked.is_none() {
                    say!(project, "{id}: nothing changed");
                } else if !changed.is_empty() {
                    say!(project, "{id}: changed {}", changed.join(", "));
                }
            }
            if let Some(marked) = &marked {
                if matches!(mark, Some(Mark::Planned)) {
                    say!(project, "{id}: planned");
                } else {
                    let day = release.released_at().map(Instant::date).unwrap_or_default();
                    say!(project, "{id}: released {day}");
                    if !marked.unmerged.is_empty() {
                        say!(
                            project,
                            "  done but not merged in a PR: {}",
                            joined(&marked.unmerged, ", ")
                        );
                    }
                    if !marked.open.is_empty() {
                        say!(
                            project,
                            "  still open (--force): {}",
                            joined(&marked.open, ", ")
                        );
                    }
                }
            }
        }
        ReleaseCommand::Rename { release_id, new } => {
            if ctx.dry_run {
                say!(
                    folder,
                    "[dry-run] would rename release {release_id} to {new}"
                );
                return Ok(());
            }
            let new = ReleaseId::parse(&new)?;
            let project = folder.project()?;
            let release_id = release_to_find(project, &release_id)?;
            let renamed = rename_release(project, &release_id, &new)?;
            if ctx.json {
                print_json(&ReleaseRename {
                    from: &renamed.from,
                    to: &renamed.to,
                    tasks: renamed.tasks,
                    archived: renamed.archived,
                    sprints: &renamed.sprints,
                });
                return Ok(());
            }
            let n = renamed.tasks + renamed.archived;
            let mut line = format!(
                "Renamed the release “{}” to “{}”: {n} task{}",
                renamed.from,
                renamed.to,
                if n == 1 { "" } else { "s" }
            );
            if renamed.archived > 0 {
                let _ = write!(line, " ({} archived)", renamed.archived);
            }
            if renamed.sprints > 0 {
                let s = renamed.sprints;
                let _ = write!(line, " and {s} sprint{}", if s == 1 { "" } else { "s" });
            }
            say!(project, "{line} follow it.");
        }
        ReleaseCommand::Archive { release_id } => {
            if ctx.dry_run {
                say!(folder, "[dry-run] would archive release {release_id}");
                return Ok(());
            }
            let project = folder.project()?;
            let release_id = release_to_find(project, &release_id)?;
            let release = archive_release(project, &release_id)?;
            if ctx.json {
                print_json(&ReleaseDetails::of(release));
            } else {
                say!(project, "Archived the release “{}”.", release.id());
            }
        }
        ReleaseCommand::Notes { release_id } => {
            let project = folder.project()?;
            let release_id = release_to_find(project, &release_id)?;
            let notes = release_notes(project, &release_id)?;
            if ctx.json {
                print_json(&notes);
            } else {
                for line in describe_notes(&notes) {
                    say!(project, "{line}");
                }
            }
        }
    }
    Ok(())
}

/// `atm release add --json`: the release, and the tasks its pull requests put in it.
#[derive(Serialize)]
struct ReleaseAddition<'a, R, T> {
    release: R,
    tasks: &'a T,
}

/// `atm release edit --json` with a mark: the release, and the tasks still open and not merged in it.
#[derive(Serialize)]
struct ReleaseMark<'a, R, O, U> {
    release: R,
    open: &'a O,
    unmerged: &'a U,
}

/// `atm release rename --json`: its ID before and now, and the tasks and sprints that follow it.
#[derive(Serialize)]
struct ReleaseRename<'a, I, N, S> {
    from: &'a I,
    to: &'a I,
    tasks: N,
    archived: N,
    sprints: &'a S,
}

#[cfg(test)]
mod tests;
