use std::path::Path;

use atm_common::sync_status::SyncOutcome;
use atm_common::{Error, Result, SprintId, TaskId};
use atm_lib::Project;
use atm_lib::archive::{ArchiveRequest, KeptTask, archive_finished, unarchive_tasks};
use atm_lib::maintenance::{HookState, ReadmeState};
use atm_lib::maintenance::{StoreMaintenance, merge_versions};
use atm_lib::reviews::ReviewConversion;
use atm_lib::settings::{ProjectSetup, ProjectSetupPlan, plan_project_setup, set_up_project};
use clap::Subcommand;
use serde::Serialize;

use super::{Context, WorkingFolder, joined, print_json};

/// The task files' maintenance commands.
#[derive(Debug, Subcommand)]
pub enum DbCommand {
    /// Move tasks.json into .agentic-task-manager/, set up the folder, and convert an older atm's code reviews.
    Migrate,
    /// git's merge driver for tasks.json and the reviews' files (git runs it; `db init` registers it).
    #[command(hide = true)]
    MergeDriver {
        base: String,
        ours: String,
        theirs: String,
        path: Option<String>,
    },
    /// Move finished tasks to tasks-archive.json (with --dry-run: say which, and move nothing).
    Archive {
        #[arg(long)]
        sprint: Vec<String>,
        #[arg(long)]
        before: Option<String>,
        #[arg(long = "keep-days")]
        keep_days: Option<f64>,
    },
    /// Bring archived tasks back into tasks.json.
    Unarchive {
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Give tasks.json a meta.id and register the merge driver.
    Init {
        #[arg(long = "meta-file")]
        meta_file: Option<String>,
    },
    /// Move the project's tasks, inbox and reviews to another store (sidedb or json-git), commit it, and sync.
    Convert {
        #[arg(long)]
        to: String,
    },
}

pub(crate) fn maintenance(project: &Project) -> Result<StoreMaintenance> {
    project
        .store_maintenance()
        .ok_or_else(|| Error::Invalid("this project's store has no task files to maintain".into()))
}

fn describe_ids<T: std::fmt::Display>(ids: &[T], limit: usize) -> String {
    let mut text = joined(&ids[..ids.len().min(limit)], ", ");
    if ids.len() > limit {
        text = format!("{text} and {} more", ids.len() - limit);
    }
    text
}

fn said(ids: &[Option<TaskId>]) -> Vec<String> {
    ids.iter().map(|id| said_one(id.as_ref())).collect()
}

fn said_one(id: Option<&TaskId>) -> String {
    id.map_or_else(|| "None".to_owned(), ToString::to_string)
}

fn describe_kept(kept: &[KeptTask]) -> String {
    let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
    for k in kept {
        let id = said_one(k.id.as_ref());
        match groups.iter_mut().find(|(r, _)| *r == k.reason) {
            Some((_, ids)) => ids.push(id),
            None => groups.push((&k.reason, vec![id])),
        }
    }
    groups
        .iter()
        .map(|(reason, ids)| format!("{} ({reason})", describe_ids(ids, 12)))
        .collect::<Vec<_>>()
        .join("; ")
}

fn archive(
    ctx: Context,
    folder: &mut WorkingFolder,
    sprints: &[String],
    before: Option<String>,
    keep_days: Option<f64>,
) -> Result<()> {
    let sprints = sprints
        .iter()
        .map(|name| {
            SprintId::parse(name).map_err(|_| {
                Error::Invalid(format!("no sprint {}", atm_common::quote::quoted(name)))
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let request = ArchiveRequest {
        sprints,
        before,
        keep_days,
        dry_run: ctx.dry_run,
    };
    let whole = request.sprints.is_empty() && request.before.is_none();
    let project = folder.project()?;
    let result = archive_finished(project, &request)?;
    let inbox_moved = if whole && !ctx.dry_run {
        atm_lib::inbox::archive(project, keep_days)?
    } else {
        Vec::new()
    };
    let (ids, dropped, kept) = (&result.moved, &result.duplicates_dropped, &result.kept);
    let (tasks_kb, archive_kb) = (
        result.sizes.working.kilobytes(),
        result.sizes.archive.kilobytes(),
    );
    if ctx.json {
        print_json(&ArchiveAnswer {
            moved: ids,
            dry_run: ctx.dry_run,
            tasks_kb,
            archive_kb,
            duplicates_dropped: dropped,
            kept,
            inbox_moved: &inbox_moved,
        });
        return Ok(());
    }
    if !inbox_moved.is_empty() {
        say!(
            project,
            "Archived {} inbox item(s): {}.",
            inbox_moved.len(),
            joined(&inbox_moved, ", ")
        );
    }
    if !dropped.is_empty() && !ctx.dry_run {
        say!(
            project,
            "Kept {} in tasks.json and dropped the archive's copy (an interrupted move).",
            describe_ids(&said(dropped), 12)
        );
    }
    if ids.is_empty() {
        say!(project, "Nothing to archive.");
    } else if ctx.dry_run {
        say!(
            project,
            "Would archive {} task(s): {}.",
            ids.len(),
            describe_ids(&said(ids), 12)
        );
    } else {
        say!(
            project,
            "Archived {} task(s): {}. tasks.json is now {tasks_kb} KB, tasks-archive.json {archive_kb} KB.",
            ids.len(),
            describe_ids(&said(ids), 12)
        );
    }
    if !kept.is_empty() {
        say!(
            project,
            "{} {} finished: {}.",
            if ctx.dry_run { "Would keep" } else { "Kept" },
            kept.len(),
            describe_kept(kept)
        );
    }
    Ok(())
}

#[derive(Serialize)]
struct ArchiveAnswer<'a, T, D, K, I> {
    moved: &'a T,
    dry_run: bool,
    tasks_kb: u64,
    archive_kb: u64,
    duplicates_dropped: &'a D,
    kept: &'a K,
    #[serde(skip_serializing_if = "<[I]>::is_empty")]
    inbox_moved: &'a [I],
}

#[derive(Serialize)]
struct UnarchiveAnswer<'a, T, I> {
    restored: &'a [T],
    moves_back: &'a [T],
    #[serde(skip_serializing_if = "<[I]>::is_empty")]
    inbox_restored: &'a [I],
}

#[derive(Serialize)]
struct MetaWritten<'a, K> {
    created: &'a bool,
    keys: &'a K,
}

#[derive(Serialize)]
struct InitAnswer<'a, K, P, R> {
    meta: Option<MetaWritten<'a, K>>,
    project_id: &'a P,
    repository: &'a R,
    git: bool,
    driver_registered: bool,
    gitattributes_added: bool,
    readme: Option<ReadmeState>,
    rewrite_hook: &'a Option<atm_lib::maintenance::RewriteHook>,
}

#[derive(Serialize)]
struct InitPlanAnswer<'a, K, P, R, S> {
    meta: Option<MetaWritten<'a, K>>,
    project_id: &'a P,
    gives_id: bool,
    repository: &'a R,
    #[serde(flatten)]
    store: &'a S,
}

#[derive(Serialize)]
struct MergeAnswer<'a, C> {
    conflicts: &'a C,
}

fn unarchive(ctx: Context, folder: &mut WorkingFolder, ids: &[String]) -> Result<()> {
    if ctx.dry_run {
        say!(folder, "[dry-run] would unarchive {}", ids.join(", "));
        return Ok(());
    }
    let project = folder.project()?;
    let (items, tasks): (Vec<String>, Vec<String>) = ids
        .iter()
        .cloned()
        .partition(|id| atm_common::inbox::ItemReference::parse(id).is_some());
    let items: Vec<atm_common::inbox::ItemReference> = items
        .iter()
        .filter_map(|id| atm_common::inbox::ItemReference::parse(id))
        .collect();
    let back = if items.is_empty() {
        Vec::new()
    } else {
        atm_lib::inbox::unarchive(project, &items)?
    };
    let result = if tasks.is_empty() {
        None
    } else {
        let stored = project.resolve_tasks(&tasks)?;
        Some(unarchive_tasks(project, &stored)?)
    };
    let (restored, moves_back) =
        result.map_or_else(|| (Vec::new(), Vec::new()), |r| (r.restored, r.moves_back));
    if ctx.json {
        print_json(&UnarchiveAnswer {
            restored: &restored,
            moves_back: &moves_back,
            inbox_restored: &back,
        });
        return Ok(());
    }
    say!(project, "Brought back {} from the archive.", ids.join(", "));
    let again = &moves_back;
    if !again.is_empty() {
        let one = again.len() == 1;
        say!(
            project,
            "{} {} finished: the next `atm db archive` moves {} back, unless reopened (`atm task state <id> todo --reason …`).",
            describe_ids(again, 12),
            if one { "is" } else { "are" },
            if one { "it" } else { "them" }
        );
    }
    Ok(())
}

fn init(
    ctx: Context,
    folder: &mut WorkingFolder,
    cwd: &Path,
    meta_file: Option<&str>,
) -> Result<()> {
    let new = match meta_file.filter(|m| !m.is_empty()) {
        Some(meta_file) => {
            let text = crate::option_file::read_option_file(cwd, "meta-file", meta_file)?;
            let Ok(new) = atm_common::ProjectRecord::of_setup_text(&text) else {
                return Err(Error::Invalid(format!(
                    "{meta_file} must hold a JSON object: the meta keys to set"
                )));
            };
            Some(new)
        }
        None => None,
    };
    if ctx.dry_run {
        let plan = plan_project_setup(folder.runtime()?, cwd, new.as_ref())?;
        if ctx.json {
            print_json(&InitPlanAnswer {
                meta: plan
                    .meta
                    .as_ref()
                    .map(|(created, keys)| MetaWritten { created, keys }),
                project_id: &plan.project_id,
                gives_id: plan.gives_id,
                repository: &plan.repository,
                store: &plan.store,
            });
            return Ok(());
        }
        for line in plan_lines(&plan) {
            say!(folder, "{line}");
        }
        return Ok(());
    }
    let setup = set_up_project(folder.runtime()?, cwd, new.as_ref())?;
    folder.open(cwd)?.join_default_workspace()?;
    if ctx.json {
        print_json(&InitAnswer {
            meta: setup
                .meta
                .as_ref()
                .map(|(created, keys)| MetaWritten { created, keys }),
            project_id: &setup.project_id,
            repository: &setup.repository,
            git: setup.git,
            driver_registered: setup.driver_registered,
            gitattributes_added: setup.gitattributes_added,
            readme: setup.readme,
            rewrite_hook: &setup.rewrite_hook,
        });
        return Ok(());
    }
    for line in init_lines(&setup) {
        say!(folder, "{line}");
    }
    Ok(())
}

const README: &str = ".agentic-task-manager/README.md";
const README_SAYS: &str = "which tells agents to use atm through its skills";

fn init_lines(setup: &ProjectSetup) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some((created, keys)) = &setup.meta {
        let keys = if keys.is_empty() {
            "-".to_string()
        } else {
            keys.join(", ")
        };
        let start = if *created {
            "Created tasks.json; meta: "
        } else {
            "Updated tasks.json meta: "
        };
        lines.push(format!("{start}{keys}"));
    }
    if let Some(id) = &setup.project_id {
        lines.push(format!(
            "Gave this project an id ({id}) in tasks.json meta, for the dashboard's saved view."
        ));
    }
    if let Some(repository) = &setup.repository {
        lines.push(format!(
            "Recorded the repository address ({repository}), for commit and PR links on the dashboard."
        ));
    }
    match setup.readme {
        Some(ReadmeState::Missing) => lines.push(format!("Wrote {README}, {README_SAYS}.")),
        Some(ReadmeState::Stale) => {
            lines.push(format!("Brought {README} up to date, {README_SAYS}."));
        }
        Some(ReadmeState::Current) | None => {}
    }
    if !setup.git {
        lines.push("Not in a git repository: there is no merge driver to set up.".to_owned());
        return lines;
    }
    lines.push(format!(
        "{} the tasks.json merge driver (git config merge.atm){}",
        if setup.driver_registered {
            "Registered"
        } else {
            "Already registered"
        },
        if setup.gitattributes_added {
            " and added .agentic-task-manager/.gitattributes (staged)."
        } else {
            "; .gitattributes already set."
        }
    ));
    lines.extend(
        setup
            .rewrite_hook
            .as_ref()
            .and_then(super::vcs::rewrite_hook_line),
    );
    lines
}

fn plan_lines(plan: &ProjectSetupPlan) -> Vec<String> {
    let mut steps = Vec::new();
    let mut in_place = Vec::new();
    if let Some((created, keys)) = &plan.meta {
        let keys = if keys.is_empty() {
            "-".to_string()
        } else {
            keys.join(", ")
        };
        steps.push(if *created {
            format!("create tasks.json with the meta keys {keys}")
        } else {
            format!("update the tasks.json meta keys {keys}")
        });
    }
    if plan.gives_id {
        steps.push("give this project a meta.id in tasks.json".to_owned());
    } else if let Some(id) = &plan.project_id {
        in_place.push(format!("the project's meta.id ({id})"));
    }
    if let Some(repository) = &plan.repository {
        steps.push(format!("record the repository address ({repository})"));
    }
    let store = &plan.store;
    match store.readme {
        Some(ReadmeState::Missing) => steps.push(format!("write {README}")),
        Some(ReadmeState::Stale) => steps.push(format!("bring {README} up to date")),
        Some(ReadmeState::Current) => in_place.push(README.to_owned()),
        None => {}
    }
    if store.git {
        if store.driver_registered {
            steps.push("register the tasks.json merge driver (git config merge.atm)".to_owned());
        } else {
            in_place.push("the merge driver in git config".to_owned());
        }
        if store.gitattributes_added {
            steps.push("add .agentic-task-manager/.gitattributes (staged)".to_owned());
        } else {
            in_place.push(".gitattributes".to_owned());
        }
        match store.rewrite_hook.as_ref().map(|h| h.state) {
            Some(HookState::Missing) => steps.push("install the rewrite hook (git post-rewrite)".to_owned()),
            Some(HookState::Other) => steps.push(
                "install the rewrite hook (git post-rewrite), keeping the hook there as post-rewrite.before-atm"
                    .to_owned(),
            ),
            Some(HookState::Outdated) => steps.push("bring the rewrite hook up to date".to_owned()),
            Some(HookState::Current) => in_place.push("the rewrite hook".to_owned()),
            Some(HookState::OtherWithPrevious) | None => {}
        }
    }
    let mut lines: Vec<String> = steps
        .iter()
        .map(|s| format!("[dry-run] would {s}"))
        .collect();
    if steps.is_empty() {
        lines.push("[dry-run] nothing to do".to_owned());
    }
    if !in_place.is_empty() {
        lines.push(format!(
            "[dry-run] already in place: {}",
            in_place.join(", ")
        ));
    }
    if !store.git {
        lines.push(
            "[dry-run] not in a git repository: there is no merge driver to set up".to_owned(),
        );
    }
    lines
}

fn conversion_lines(reviews: &[ReviewConversion]) -> Vec<String> {
    reviews
        .iter()
        .map(|r| match r {
            ReviewConversion::Converted(review) => {
                format!("converted review {review} to this atm's format")
            }
            ReviewConversion::Refused { review, reason } => {
                format!("left review {review} as it was: {reason}")
            }
        })
        .collect()
}

#[derive(serde::Serialize)]
struct RefusedConversion<'a> {
    review: &'a str,
    reason: &'a str,
}

#[derive(serde::Serialize)]
struct ConversionReport<'a> {
    converted: Vec<&'a str>,
    refused: Vec<RefusedConversion<'a>>,
}

impl<'a> ConversionReport<'a> {
    fn of(reviews: &'a [ReviewConversion]) -> Self {
        let mut report = Self {
            converted: Vec::new(),
            refused: Vec::new(),
        };
        for r in reviews {
            match r {
                ReviewConversion::Converted(review) => report.converted.push(review.as_str()),
                ReviewConversion::Refused { review, reason } => {
                    report.refused.push(RefusedConversion {
                        review: review.as_str(),
                        reason,
                    });
                }
            }
        }
        report
    }
}

/// Run a `db` command in `folder`; its exit code (1 when a merge kept conflicting edits, or `migrate` left a review
/// it couldn't convert).
///
/// # Errors
/// What the store refuses.
pub fn run(command: DbCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    let cwd = folder.path();
    match command {
        DbCommand::Migrate => {
            if ctx.dry_run {
                say!(
                    folder,
                    "[dry-run] would move tasks.json into .agentic-task-manager/, set up the folder and convert an older atm's code reviews"
                );
                return Ok(0);
            }
            let project = folder.project_with_problems()?;
            let migration = maintenance(project)?.migrate()?;
            if migration.tasks_exists {
                project.join_default_workspace()?;
            }
            let reviews = atm_lib::reviews::convert_older(project)?;
            let refused = reviews
                .iter()
                .any(|r| matches!(r, ReviewConversion::Refused { .. }));
            if ctx.json {
                #[derive(serde::Serialize)]
                struct MigrateReport<'a, R: serde::Serialize> {
                    #[serde(flatten)]
                    migration: R,
                    reviews: ConversionReport<'a>,
                }
                print_json(&MigrateReport {
                    migration: migration.result,
                    reviews: ConversionReport::of(&reviews),
                });
            } else {
                for line in migration.lines.iter().chain(&conversion_lines(&reviews)) {
                    say!(project, "{line}");
                }
            }
            Ok(u8::from(refused))
        }
        DbCommand::MergeDriver {
            base,
            ours,
            theirs,
            path,
        } => {
            let conflicts = merge_versions(
                &cwd.join(base),
                &cwd.join(ours),
                &cwd.join(theirs),
                path.as_deref(),
                cwd,
                folder.runtime()?,
            )?;
            if ctx.json {
                print_json(&MergeAnswer {
                    conflicts: &conflicts,
                });
            }
            if conflicts.is_empty() {
                return Ok(0);
            }
            let file = path.as_deref().unwrap_or("tasks.json");
            esay!(
                folder,
                "atm: {file} has conflicting edits (this branch's version was kept):"
            );
            for conflict in &conflicts {
                esay!(folder, "  {conflict}");
            }
            Ok(1)
        }
        DbCommand::Archive {
            sprint,
            before,
            keep_days,
        } => archive(ctx, folder, &sprint, before, keep_days).map(|()| 0),
        DbCommand::Unarchive { ids } => unarchive(ctx, folder, &ids).map(|()| 0),
        DbCommand::Init { meta_file } => init(ctx, folder, cwd, meta_file.as_deref()).map(|()| 0),
        DbCommand::Convert { to } => convert(ctx, folder, &to).map(|()| 0),
    }
}

fn convert(ctx: Context, folder: &mut WorkingFolder, to: &str) -> Result<()> {
    let project = folder.project_with_problems()?;
    let target = atm_lib::convert::target_of(to, project.runtime().stores())?;
    if ctx.dry_run {
        say!(
            project,
            "[dry-run] would move this project's tasks, inbox and reviews to {}, commit it and sync",
            target.store
        );
        return Ok(());
    }
    let done = atm_lib::convert::convert(project, to, &mut show_progress)?;
    if ctx.json {
        print_json(&done);
        return Ok(());
    }
    say!(
        project,
        "Moved to {}: {} task(s), {} inbox item(s), {} review(s), {} rewrite(s).",
        done.to.store,
        done.tasks,
        done.inbox,
        done.reviews,
        done.rewrites
    );
    if !done.removed.is_empty() {
        say!(project, "Removed {}.", joined(&done.removed, ", "));
    }
    if let Some(commit) = &done.commit {
        say!(project, "Committed {}.", &commit[..commit.len().min(12)]);
    }
    if done.archive_kept {
        say!(
            project,
            "Every task is a working one, none archived: atm db archive moves the finished ones to the archive."
        );
    }
    if let Some(why) = &done.sync_failed {
        say!(
            project,
            "The data isn't synced yet ({why}): it goes at the next sync."
        );
    }
    Ok(())
}

fn show_progress(progress: atm_lib::convert::ConversionProgress) {
    use atm_lib::convert::ConvertedPart;
    let part = match progress.part {
        ConvertedPart::Tasks => "tasks",
        ConvertedPart::InboxItems => "inbox items",
        ConvertedPart::Reviews => "reviews",
    };
    crate::output::progress(
        &format!("Moving {part}: {} of {}", progress.done, progress.total),
        progress.done == progress.total,
    );
}

pub fn sync(ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    if ctx.dry_run {
        say!(
            folder,
            "[dry-run] would sync this project's data with its remote"
        );
        return Ok(());
    }
    let project = folder.project()?;
    if ctx.json {
        print_json(&atm_lib::sync::sync_with_upstream(project, &())?);
        return Ok(());
    }
    let report = synced_showing_progress(project)?;
    if let Some(followed) = &report.followed {
        say!(
            project,
            "The project moved to {} upstream: this clone follows it, its changes carried there. Pull when you can.",
            followed.store
        );
    }
    for (what, outcome) in [("Tasks", report.tasks), ("Reviews", report.reviews)] {
        say!(project, "{}", sync_line(what, outcome));
    }
    if let Some(waiting) = &report.waiting {
        say!(project, "{}", sentence(waiting.line()));
    }
    Ok(())
}

fn synced_showing_progress(project: &Project) -> Result<atm_lib::sync::SyncReport> {
    let progress = SyncProgressLine::default();
    let report = std::thread::scope(|scope| {
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let shown = &progress;
        scope.spawn(move || {
            while stopped.recv_timeout(std::time::Duration::from_secs(1))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                shown.tick();
            }
        });
        let report = atm_lib::sync::sync_with_upstream(project, &progress);
        drop(stop);
        report
    });
    progress.end();
    report
}

fn sentence(line: &str) -> String {
    let mut chars = line.chars();
    chars.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), chars.as_str())
    })
}

fn sync_line(what: &str, outcome: SyncOutcome) -> String {
    match outcome {
        SyncOutcome::Synced => format!("{what}: synced with the remote."),
        SyncOutcome::NothingToSync(why) => format!("{what}: nothing to sync, {why}."),
    }
}

mod sync_progress;
use sync_progress::SyncProgressLine;

#[cfg(test)]
mod tests;
