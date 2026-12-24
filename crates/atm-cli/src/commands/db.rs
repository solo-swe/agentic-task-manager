//! `atm db`: the task files' maintenance: migrate, the merge driver, archive,
//! unarchive and init.

use std::path::Path;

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
        /// The common ancestor's version
        base: String,
        /// This branch's version (written with the result)
        ours: String,
        /// The other branch's version
        theirs: String,
        /// The file being merged, from the repository's root (a driver registered before 0.40.0 doesn't pass it)
        path: Option<String>,
    },
    /// Move finished tasks to tasks-archive.json (with --dry-run: say which, and move nothing).
    Archive {
        /// Only this sprint's finished tasks (repeatable)
        #[arg(long)]
        sprint: Vec<String>,
        /// Only those finished before this date (YYYY-MM-DD)
        #[arg(long)]
        before: Option<String>,
        /// Keep those finished in the last this many days
        #[arg(long = "keep-days")]
        keep_days: Option<f64>,
    },
    /// Bring archived tasks back into tasks.json.
    Unarchive {
        /// Task IDs
        #[arg(required = true)]
        ids: Vec<String>,
    },
    /// Give tasks.json a meta.id and register the merge driver.
    Init {
        /// Set tasks.json meta from a JSON object
        #[arg(long = "meta-file")]
        meta_file: Option<String>,
    },
    /// Move the project's tasks, inbox and reviews to another store (sidedb or json-git), commit it, and sync.
    Convert {
        /// The store to move to: sidedb, or json-git (the task files)
        #[arg(long)]
        to: String,
    },
}

/// The store operations of `project` (`project.store_maintenance()`).
///
/// # Errors
/// Its store has no such operations (it keeps no task files).
pub(crate) fn maintenance(project: &Project) -> Result<StoreMaintenance> {
    project
        .store_maintenance()
        .ok_or_else(|| Error::Invalid("this project's store has no task files to maintain".into()))
}

/// "T-1, T-2 and 3 more": the first `limit` IDs.
fn describe_ids<T: std::fmt::Display>(ids: &[T], limit: usize) -> String {
    let mut text = joined(&ids[..ids.len().min(limit)], ", ");
    if ids.len() > limit {
        text = format!("{text} and {} more", ids.len() - limit);
    }
    text
}

/// The archive's IDs as said: a task stored without one is `None`, as it always was.
fn said(ids: &[Option<TaskId>]) -> Vec<String> {
    ids.iter().map(|id| said_one(id.as_ref())).collect()
}

/// One of the archive's IDs as said.
fn said_one(id: Option<&TaskId>) -> String {
    id.map_or_else(|| "None".to_owned(), ToString::to_string)
}

/// "T-010 (in open PR #1); T-011, T-012 (finished in the last 14 days)": grouped by reason, in first-seen order.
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
    // A sprint to find: one that can't be a sprint's name is none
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
    // The inbox's decided items too (ATM-760, docs/inbox-design.md §4), by the same keep-days, when the archive isn't
    // limited to a sprint or a date (those are the tasks')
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

/// `atm db archive --json`: the tasks moved (or that would be), the files' sizes after, the copies dropped, the
/// finished tasks kept, and the inbox items moved (left out when none).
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

/// `atm db unarchive --json`: the tasks brought back, those the next archive moves back, and the inbox items (left
/// out when none).
#[derive(Serialize)]
struct UnarchiveAnswer<'a, T, I> {
    restored: &'a [T],
    moves_back: &'a [T],
    #[serde(skip_serializing_if = "<[I]>::is_empty")]
    inbox_restored: &'a [I],
}

/// What `atm db init --meta-file` did to the meta: whether it made tasks.json, and the keys it set.
#[derive(Serialize)]
struct MetaWritten<'a, K> {
    created: &'a bool,
    keys: &'a K,
}

/// `atm db init --json`: the meta file's work (none without one), the project's new ID and repository address (none
/// when it had them), whether it is in git, and whether .gitattributes was added.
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

/// `atm db init --dry-run --json`: what the real run would do, decided as it decides (ATM-971), and the `meta.id`
/// the project has already; the git keys as the real run's answer has them.
#[derive(Serialize)]
struct InitPlanAnswer<'a, K, P, R, S> {
    meta: Option<MetaWritten<'a, K>>,
    project_id: &'a P,
    gives_id: bool,
    repository: &'a R,
    #[serde(flatten)]
    store: &'a S,
}

/// `atm db merge-driver --json`: the conflicting edits kept as this branch had them.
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
    // Inbox items (ATM-IN-3 or IN-3, ATM-831) come back into the inbox (ATM-760); the rest are tasks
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
            // serde reads a struct from a list too, its fields in order: only an object is the keys to set
            let object = text.trim_start().starts_with('{');
            let Some(new) = serde_json::from_str::<atm_common::ProjectInfo>(&text)
                .ok()
                .filter(|_| object)
            else {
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
    // The dashboard lists every project atm runs in
    folder.open(cwd)?.join_default_workspace()?;
    if ctx.json {
        // What the meta file did, for `--json` too (ATM-679, audit C11): none without one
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

/// The task folder's README, as `db init` names it.
const README: &str = ".agentic-task-manager/README.md";
/// What the README is for, said after it is written.
const README_SAYS: &str = "which tells agents to use atm through its skills";

/// What `atm db init` says it did.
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

/// What `atm db init --dry-run` says: the steps the real run would take, then what is already in place.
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

/// What `db migrate` says of the reviews it converted, one line each.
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

/// A review `db migrate` left as it was, and why.
#[derive(serde::Serialize)]
struct RefusedConversion<'a> {
    review: &'a str,
    reason: &'a str,
}

/// `db migrate --json`'s `reviews`: those converted, and those left as they were with why.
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
            // Its task data as it is: migrating doesn't work on the tasks, and a file with problems is moved too
            let project = folder.project_with_problems()?;
            let migration = maintenance(project)?.migrate()?;
            // Every skill runs migrate first: a project with task data joins its default workspace
            if migration.tasks_exists {
                project.join_default_workspace()?;
            }
            // An older atm's reviews, once the task file is where this atm keeps it (CR-520 c15)
            let reviews = atm_lib::reviews::convert_older(project)?;
            let refused = reviews
                .iter()
                .any(|r| matches!(r, ReviewConversion::Refused { .. }));
            if ctx.json {
                /// `db migrate --json`: what jsongit's migration reports, and the reviews it converted.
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

/// `db convert --to <store>`: the project's data moved there (ATM-1086), said as what was carried, removed and
/// committed.
fn convert(ctx: Context, folder: &mut WorkingFolder, to: &str) -> Result<()> {
    let target = atm_lib::convert::StoreTarget::parse(to)?;
    if ctx.dry_run {
        say!(
            folder,
            "[dry-run] would move this project's tasks, inbox and reviews to {}, commit it and sync",
            target.name()
        );
        return Ok(());
    }
    // Its data as it is: a task file left from before a move is what it carries over
    let project = folder.project_with_problems()?;
    let done = atm_lib::convert::convert(project, target)?;
    if ctx.json {
        print_json(&done);
        return Ok(());
    }
    say!(
        project,
        "Moved to {}: {} task(s), {} inbox item(s), {} review(s), {} rewrite(s).",
        target.name(),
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
    if target == atm_lib::convert::StoreTarget::JsonGit {
        // sidedb keeps no archive: every task it held is a working task again
        say!(
            project,
            "Every task is in tasks.json, none archived: atm db archive moves the finished ones to the archive."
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

/// `atm sync --json`'s answer.
#[derive(serde::Serialize)]
struct SyncAnswer {
    carrier: atm_lib::sync::DataCarrier,
}

/// `atm sync`: the project's stores on sidedb synced with its remote now; on the task files, said that git carries
/// them.
pub fn sync(ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    if ctx.dry_run {
        say!(
            folder,
            "[dry-run] would sync this project's data with its remote"
        );
        return Ok(());
    }
    let project = folder.project()?;
    let carrier = atm_lib::sync::sync(project)?;
    if ctx.json {
        print_json(&SyncAnswer { carrier });
        return Ok(());
    }
    match carrier {
        atm_lib::sync::DataCarrier::Sidedb => say!(project, "Synced with the remote."),
        atm_lib::sync::DataCarrier::Git => say!(
            project,
            "Nothing to sync: this project's data is in its files, which git pushes and pulls."
        ),
    }
    Ok(())
}

#[cfg(test)]
mod tests;
