//! `atm workspace`: the workspaces, named lists of projects (ADR-003 §1, §3), through atm-lib's `Workspaces`. Each
//! command that works on one takes it first and defaults to `default`; `add-project` adds the current folder's project
//! by default. Every other atm command works on the project in the current folder and never takes a workspace.

use std::path::Path;
use std::sync::Arc;

use atm_common::workspace_ids::WorkspaceId;
use atm_common::workspace_record::Registration;
use atm_common::{
    Error, MachineId, ProjectEntry, ProjectId, RemoteEntryKey, Result, WorkspaceLook,
};
use atm_lib::Workspaces;
use atm_lib::machines::{ChosenProject, RemoteChoice, by_id_or_name};
use atm_lib::workspaces::{RemoteListEntry, Workspace, remote_entries, workspace_id};
use clap::Subcommand;
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

const DEFAULT: &str = "default";

/// The workspace commands.
#[derive(Debug, Subcommand)]
pub enum WorkspaceCommand {
    /// List the workspaces, with how many projects each has and which was opened last.
    List,
    /// Make a workspace, with no projects.
    Create {
        /// Its ID (letters, digits, '.', '_' and '-')
        workspace: String,
    },
    /// Delete a workspace (its projects stay where they are, and in the other workspaces). Not `default`.
    Delete {
        /// The workspace
        workspace: String,
    },
    /// Rename a workspace. Not `default`.
    Rename {
        /// The workspace
        workspace: String,
        /// Its new ID
        new: String,
    },
    /// Change how a workspace looks: its display name, its icon (a Lucide name) and its color; an empty value clears
    /// one.
    Edit {
        /// The workspace
        workspace: String,
        /// Its name as shown (its ID stays; `atm workspace rename` changes that)
        #[arg(long)]
        name: Option<String>,
        /// One of the Lucide icons the Workspaces screen offers, by name (briefcase, house, rocket, …), shown in the
        /// switcher
        #[arg(long)]
        icon: Option<String>,
        /// Its color, one of green, blue, purple, orange, pink, cyan, yellow, red (`--tint`: atm's `--color` is the
        /// terminal's)
        #[arg(long, value_name = "COLOR")]
        tint: Option<String>,
    },
    /// Move a workspace in the list (the order the app's switcher shows): before another, or to the end.
    Move {
        /// The workspace
        workspace: String,
        /// The workspace it goes before (default: the end)
        #[arg(long)]
        before: Option<String>,
    },
    /// List a workspace's projects, the missing ones marked.
    Projects {
        /// The workspace (default: `default`)
        workspace: Option<String>,
    },
    /// Add a project to a workspace: `add-project [WORKSPACE] [FOLDER]`; or another machine's, `add-project --machine
    /// MACHINE (PROJECT | --all) [--server-workspace W] [WORKSPACE]`.
    AddProject {
        /// The workspace (default: `default`); with --machine, the project's ID there (unless --all)
        workspace: Option<String>,
        /// The project's folder (default: here); with --machine, the workspace
        folder: Option<String>,
        /// A machine of `atm machine list`, by its ID or its name: its project (by its ID or name there), read through
        /// its connection, rather than a folder here
        #[arg(long)]
        machine: Option<String>,
        /// With --machine: all of its workspace's projects, now and later (no connection needed)
        #[arg(long, requires = "machine")]
        all: bool,
        /// With --machine: its workspace the project is in (default: `default`)
        #[arg(long, requires = "machine", value_name = "W")]
        server_workspace: Option<String>,
    },
    /// Remove a project from a workspace: `remove-project [WORKSPACE] PROJECT`; or another machine's,
    /// `remove-project --machine MACHINE (PROJECT | --all) [--server-workspace W] [WORKSPACE]`.
    RemoveProject {
        /// The workspace, then the project; or the project alone, in `default`. With --machine, the project's ID or
        /// name there (unless --all)
        #[arg(required_unless_present = "machine")]
        first: Option<String>,
        /// The project's ID or path, after a workspace; with --machine, the workspace
        second: Option<String>,
        /// A machine of `atm machine list`, by its ID or its name: its project the workspace lists, rather than one
        /// here. Nothing on the machine changes, and it stays listed
        #[arg(long)]
        machine: Option<String>,
        /// With --machine: the entry for all of its workspace's projects
        #[arg(long, requires = "machine")]
        all: bool,
        /// With --machine: its workspace the entry is of (default: whichever lists it, when only one does)
        #[arg(long, requires = "machine", value_name = "W")]
        server_workspace: Option<String>,
    },
    /// Remove a workspace's projects whose folder is gone.
    Prune {
        /// The workspace (default: `default`)
        workspace: Option<String>,
    },
}

/// With `--dry-run`, say what would be done; whether it was a dry run ([`Context::dry`]).
fn dry(ctx: Context, what: &str) -> bool {
    ctx.dry(what)
}

fn workspace(workspaces: &Workspaces, id: Option<&str>) -> Result<Arc<Workspace>> {
    let id = workspace_id(id.unwrap_or(DEFAULT))?;
    workspaces
        .get(&id)
        .ok_or_else(|| Error::NotFound(format!("no workspace {id} (see `atm workspace list`)")))
}

/// A project's entry in a line: its ID, name and folder (`None` for one the file doesn't give).
fn describe_entry(entry: &ProjectEntry) -> String {
    format!(
        "{}  {}  {}",
        entry.id().map_or("None", |id| id.as_str()),
        entry.name().unwrap_or("None"),
        entry.path()
    )
}

fn damaged_notice(workspace: &WorkspaceId, damaged: Option<&str>) {
    if let Some(damaged) = damaged {
        println!(
            "The workspace {workspace} (workspaces/{workspace}.json) was unreadable: moved it to {damaged} and started an empty one."
        );
    }
}

/// A workspace's look in words: `work: briefcase "Work", blue`, or `work: as its ID` with nothing set.
fn describe_look(id: &str, look: &WorkspaceLook) -> String {
    let mut parts = Vec::new();
    if let Some(icon) = &look.icon {
        parts.push(icon.clone());
    }
    if let Some(name) = &look.name {
        parts.push(format!("{name:?}"));
    }
    let shown = parts.join(" ");
    match (shown.is_empty(), look.color.as_deref()) {
        (true, None) => format!("{id}: as its ID, no icon or color"),
        (true, Some(color)) => format!("{id}: {color}"),
        (false, None) => format!("{id}: {shown}"),
        (false, Some(color)) => format!("{id}: {shown}, {color}"),
    }
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// `atm workspace create WORKSPACE`.
fn create(workspaces: &Workspaces, workspace: &str, ctx: Context) -> Result<()> {
    if dry(ctx, &format!("make the workspace {workspace}")) {
        return Ok(());
    }
    let made = workspaces.create(&WorkspaceId::parse(workspace)?)?;
    if ctx.json {
        print_json(&WorkspaceCreation {
            workspace,
            created: made,
        });
    } else if made {
        println!(
            "Made the workspace {workspace}. `atm workspace add-project {workspace} [FOLDER]` adds a project."
        );
    } else {
        println!("There is a workspace {workspace} already.");
    }
    Ok(())
}

/// Run a workspace command in `folder`, on the user's workspaces ([`WorkingFolder::workspaces`]).
///
/// # Errors
/// What atm-lib refuses: no such workspace or project, `default` deleted or renamed, an ID that isn't one or is taken,
/// a folder without a task file or one that opted out, the state folder's lock or files, atm's configuration.
pub fn run(command: WorkspaceCommand, ctx: Context, folder: &WorkingFolder) -> Result<()> {
    let workspaces = folder.workspaces()?;
    let cwd = folder.path();
    match command {
        WorkspaceCommand::List => {
            list(&workspaces, ctx);
            Ok(())
        }
        WorkspaceCommand::Create { workspace } => create(&workspaces, &workspace, ctx),
        WorkspaceCommand::Delete { workspace } => {
            if dry(ctx, &format!("delete the workspace {workspace}")) {
                return Ok(());
            }
            workspaces.delete(&workspace_id(&workspace)?)?;
            if ctx.json {
                print_json(&WorkspaceDeletion {
                    workspace: &workspace,
                    deleted: true,
                });
            } else {
                println!("Deleted the workspace {workspace}; its projects are where they were.");
            }
            Ok(())
        }
        WorkspaceCommand::Rename { workspace, new } => {
            if dry(ctx, &format!("rename the workspace {workspace} to {new}")) {
                return Ok(());
            }
            workspaces.rename(&workspace_id(&workspace)?, &WorkspaceId::parse(&new)?)?;
            if ctx.json {
                print_json(&WorkspaceRename {
                    workspace: &new,
                    was: &workspace,
                });
            } else {
                println!("Renamed the workspace {workspace} to {new}.");
            }
            Ok(())
        }
        WorkspaceCommand::Edit {
            workspace,
            name,
            icon,
            tint,
        } => edit(
            &workspaces,
            &workspace,
            [name.as_deref(), icon.as_deref(), tint.as_deref()],
            ctx,
        ),
        WorkspaceCommand::Move { workspace, before } => {
            move_workspace(&workspaces, &workspace, before.as_deref(), ctx)
        }
        WorkspaceCommand::Projects { workspace: id } => {
            projects(folder.runtime()?, &workspaces, id.as_deref(), ctx)
        }
        WorkspaceCommand::AddProject {
            workspace: first,
            folder: second,
            machine: Some(machine),
            all,
            server_workspace,
        } => {
            let (remote, id) =
                remote_arguments("add-project", machine, first, second, all, server_workspace)?;
            add_remote_project(folder.runtime()?, &workspaces, id.as_deref(), &remote, ctx)
        }
        WorkspaceCommand::AddProject {
            workspace: id,
            folder: project_folder,
            ..
        } => add_project(
            &workspaces,
            id.as_deref(),
            project_folder.as_deref(),
            ctx,
            cwd,
        ),
        WorkspaceCommand::RemoveProject {
            first,
            second,
            machine: Some(machine),
            all,
            server_workspace,
        } => {
            let (remote, id) = remote_arguments(
                "remove-project",
                machine,
                first,
                second,
                all,
                server_workspace,
            )?;
            remove_remote_project(folder.runtime()?, &workspaces, id.as_deref(), &remote, ctx)
        }
        WorkspaceCommand::RemoveProject { first, second, .. } => {
            let (id, target) = local_removal(first, second);
            remove_project(&workspaces, id.as_deref(), &target, ctx, cwd)
        }
        WorkspaceCommand::Prune { workspace: id } => prune(&workspaces, id.as_deref(), ctx),
    }
}

/// `remove-project [WORKSPACE] PROJECT`'s words: the workspace, when two were given, and the project. clap requires the
/// first word without --machine.
fn local_removal(first: Option<String>, second: Option<String>) -> (Option<String>, String) {
    let first = first.unwrap_or_default();
    match second {
        Some(project) => (Some(first), project),
        None => (None, first),
    }
}

/// `atm workspace edit WORKSPACE [--name] [--icon] [--tint]` (ATM-839): `[name, icon, color]`, each given or not.
fn edit(
    workspaces: &Workspaces,
    workspace: &str,
    [name, icon, color]: [Option<&str>; 3],
    ctx: Context,
) -> Result<()> {
    if name.is_none() && icon.is_none() && color.is_none() {
        return Err(Error::Invalid(
            "say what to change: --name, --icon or --tint (an empty value clears one)".into(),
        ));
    }
    if dry(ctx, &format!("change how the workspace {workspace} looks")) {
        return Ok(());
    }
    let edited = workspaces.edit(&workspace_id(workspace)?, name, icon, color)?;
    if ctx.json {
        print_json(&edited);
    } else {
        println!("{}", describe_look(workspace, &edited.look));
    }
    Ok(())
}

/// `atm workspace move WORKSPACE [--before OTHER]` (ATM-839).
fn move_workspace(
    workspaces: &Workspaces,
    workspace: &str,
    before: Option<&str>,
    ctx: Context,
) -> Result<()> {
    let to = before.map_or_else(|| "to the end".to_string(), |b| format!("before {b}"));
    if dry(ctx, &format!("move the workspace {workspace} {to}")) {
        return Ok(());
    }
    let before = before.map(workspace_id).transpose()?;
    let order = workspaces.move_before(&workspace_id(workspace)?, before.as_ref())?;
    if ctx.json {
        print_json(&WorkspaceOrder {
            workspace,
            order: &order,
        });
    } else {
        let order: Vec<&str> = order.iter().map(WorkspaceId::as_str).collect();
        println!(
            "Moved the workspace {workspace} {to}: {}.",
            order.join(", ")
        );
    }
    Ok(())
}

/// `atm workspace add-project [WORKSPACE] [FOLDER]`.
fn add_project(
    workspaces: &Workspaces,
    id: Option<&str>,
    folder: Option<&str>,
    ctx: Context,
    cwd: &Path,
) -> Result<()> {
    let found = workspace(workspaces, id)?;
    let what = format!(
        "add {} to the workspace {}",
        folder.unwrap_or("this folder"),
        found.id()
    );
    if dry(ctx, &what) {
        return Ok(());
    }
    let result = found.add_project(folder, cwd)?;
    if ctx.json {
        print_json(&result);
        return Ok(());
    }
    damaged_notice(found.id(), result.damaged.as_deref());
    let verb = if result.result == Registration::Added {
        "Added to"
    } else {
        "Already in"
    };
    let described = result
        .project
        .as_ref()
        .map_or_else(|| "None  None  None".to_string(), describe_entry);
    println!("{verb} {}: {described}", found.id());
    Ok(())
}

/// The arguments of `command --machine` (`add-project` or `remove-project`), its two words read as
/// `(PROJECT | --all) [WORKSPACE]`: which of the machine's projects, and the workspace here.
///
/// # Errors
/// `Invalid` for a project with `--all`, or none without it.
fn remote_arguments(
    command: &str,
    machine: String,
    first: Option<String>,
    second: Option<String>,
    all: bool,
    server_workspace: Option<String>,
) -> Result<(RemoteProjectArguments, Option<String>)> {
    let (project, id) = if all {
        if second.is_some() {
            return Err(Error::Invalid(format!(
                "--all takes no project: `{command} --machine M --all [WORKSPACE]`"
            )));
        }
        (None, first)
    } else {
        let project = first.ok_or_else(|| {
            Error::Invalid(format!(
                "name the machine's project, or --all: `{command} --machine M (PROJECT | --all) [WORKSPACE]`"
            ))
        })?;
        (Some(project), second)
    };
    let remote = RemoteProjectArguments {
        machine,
        project,
        server_workspace,
    };
    Ok((remote, id))
}

/// What `add-project --machine` or `remove-project --machine` was given: the machine, its project (none for all of
/// its workspace's) and that workspace.
struct RemoteProjectArguments {
    machine: String,
    project: Option<String>,
    server_workspace: Option<String>,
}

/// `atm workspace add-project --machine MACHINE (PROJECT | --all) [--server-workspace W] [WORKSPACE]` (ATM-1044): a
/// project of the machine's workspace `W`, its name and folder read through the machine's connection, or all of that
/// workspace's (no connection needed). Nothing on the machine changes.
fn add_remote_project(
    runtime: &atm_lib::AtmRuntime,
    workspaces: &Workspaces,
    id: Option<&str>,
    remote: &RemoteProjectArguments,
    ctx: Context,
) -> Result<()> {
    let found = workspace(workspaces, id)?;
    let machine = runtime.machines().named(&remote.machine)?;
    let theirs = WorkspaceId::parse(remote.server_workspace.as_deref().unwrap_or(DEFAULT))?;
    let machines = runtime.machines();
    let called = machines.get(&machine)?.name().to_string();
    let what = remote.project.as_deref().map_or_else(
        || format!("all of {theirs}'s projects on {called}"),
        |p| format!("{p} of {theirs} on {called}"),
    );
    if dry(ctx, &format!("add {what} to the workspace {}", found.id())) {
        return Ok(());
    }
    let choice = match remote.project.as_deref() {
        None => RemoteChoice::All,
        Some(project) => {
            let catalog = super::machine::block_on(machines.catalog(&machine, found.id()))?;
            let listed = catalog
                .into_iter()
                .find(|w| w.id == theirs)
                .ok_or_else(|| Error::NotFound(format!("{called} has no workspace {theirs}")))?;
            // By its ID there, or its name (ATM-1056)
            let p = by_id_or_name(
                &listed.projects,
                project,
                |p| p.id.as_str(),
                |p| Some(p.name.as_str()),
                "projects",
            )?
            .ok_or_else(|| {
                Error::NotFound(format!(
                    "{called}'s workspace {theirs} has no project {project} (see `atm machine projects {machine}`)"
                ))
            })?;
            RemoteChoice::Projects(vec![ChosenProject {
                id: p.id.clone(),
                name: p.name.clone(),
                path: p.path.clone(),
            }])
        }
    };
    let added = machines.add_projects(found.id(), &machine, &theirs, &choice)?;
    if ctx.json {
        print_json(&RemoteProjectAddition {
            workspace: found.id(),
            machine: &machine,
            added,
        });
    } else if added == 0 {
        println!("Already in {}: {what}.", found.id());
    } else {
        println!("Added to {}: {what}.", found.id());
    }
    Ok(())
}

/// `atm workspace remove-project --machine MACHINE (PROJECT | --all) [--server-workspace W] [WORKSPACE]` (ATM-1107):
/// the reverse of `add-project --machine`. The entry is found among those the workspace lists of the machine (of its
/// workspace `W`, or of any of them), so no connection is needed ([`entry_to_remove`]). Nothing on the machine
/// changes, and the machine stays listed.
///
/// # Errors
/// `NotFound` for a workspace or a machine that isn't there, or an entry the workspace doesn't list; `Invalid` for
/// several it lists; the store.
fn remove_remote_project(
    runtime: &atm_lib::AtmRuntime,
    workspaces: &Workspaces,
    id: Option<&str>,
    remote: &RemoteProjectArguments,
    ctx: Context,
) -> Result<()> {
    let found = workspace(workspaces, id)?;
    let machines = runtime.machines();
    let machine = machines.named(&remote.machine)?;
    let given = remote
        .server_workspace
        .as_deref()
        .map(WorkspaceId::parse)
        .transpose()?;
    let called = machines.get(&machine)?.name().to_string();
    let listed: Vec<RemoteListEntry> = remote_entries(&found.machine_groups(), &machines.list())
        .into_iter()
        .filter(|e| e.machine == machine && given.as_ref().is_none_or(|w| e.workspace == *w))
        .collect();
    let Some(entry) = entry_to_remove(&listed, remote.project.as_deref())? else {
        let of = given
            .as_ref()
            .map_or_else(String::new, |w| format!(" of {w}"));
        let what = match (remote.project.as_deref(), &given) {
            (Some(p), _) => format!("{p}{of} on {called}"),
            (None, Some(w)) => format!("all projects of {w} on {called}"),
            (None, None) => format!("all of a workspace's projects on {called}"),
        };
        return Err(Error::NotFound(format!(
            "{} doesn't list {what} (see `atm workspace projects {}`)",
            found.id(),
            found.id()
        )));
    };
    let theirs = entry.workspace.clone();
    let project = entry.id.clone();
    let what = project.as_ref().map_or_else(
        || format!("all projects of {theirs} on {called}"),
        |p| format!("{p} of {theirs} on {called}"),
    );
    if dry(
        ctx,
        &format!("remove {what} from the workspace {}", found.id()),
    ) {
        return Ok(());
    }
    let key = project
        .as_ref()
        .map_or(RemoteEntryKey::All, RemoteEntryKey::Project);
    machines.remove_from_workspace(found.id(), &machine, &theirs, key)?;
    if ctx.json {
        print_json(&RemoteProjectRemoval {
            workspace: found.id(),
            machine: &machine,
            server_workspace: &theirs,
            project: project.as_ref(),
        });
    } else {
        println!(
            "Removed from {}: {what}. Nothing on {called} changed.",
            found.id()
        );
    }
    Ok(())
}

/// The entry `remove-project --machine` takes off, among the machine's entries `listed` (those of the server workspace
/// it was given, or of all of them): the project `named`, by its ID there or else its name (any case), as
/// `add-project --machine` takes it (ATM-1056), or all of a workspace's (none named). None when none is listed.
///
/// # Errors
/// `Invalid` when several are: the project in more than one of the machine's workspaces, a name two of its projects
/// have, or all of several workspaces'; the refusal lists them, to name one by its ID or `--server-workspace`.
fn entry_to_remove<'a>(
    listed: &'a [RemoteListEntry],
    named: Option<&str>,
) -> Result<Option<&'a RemoteListEntry>> {
    let found: Vec<&RemoteListEntry> = match named {
        None => listed.iter().filter(|e| e.all).collect(),
        Some(named) => {
            let projects = || listed.iter().filter(|e| !e.all);
            let by_id: Vec<_> = projects()
                .filter(|e| e.id.as_ref().is_some_and(|id| id.as_str() == named))
                .collect();
            if by_id.is_empty() {
                let wanted = named.to_lowercase();
                projects()
                    .filter(|e| e.name.as_ref().is_some_and(|n| n.to_lowercase() == wanted))
                    .collect()
            } else {
                by_id
            }
        }
    };
    match found.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(*one)),
        several => {
            let each: Vec<String> = several
                .iter()
                .map(|e| {
                    e.id.as_ref().map_or_else(
                        || format!("all projects of {}", e.workspace),
                        |id| format!("{id} of {}", e.workspace),
                    )
                })
                .collect();
            let what = named.map_or_else(
                || "all of a workspace's projects".to_string(),
                str::to_string,
            );
            // What tells them apart: their IDs, their workspaces there, either, or only both
            let differ = |key: &dyn Fn(&RemoteListEntry) -> String| {
                let keys: std::collections::BTreeSet<String> =
                    several.iter().map(|e| key(e)).collect();
                keys.len() == several.len()
            };
            let ids = named.is_some()
                && differ(&|e| e.id.as_ref().map_or_else(String::new, ToString::to_string));
            let workspaces = differ(&|e| e.workspace.to_string());
            let how = match (ids, workspaces) {
                (true, true) => {
                    "name one by its ID, or its workspace there with --server-workspace"
                }
                (true, false) => "name one by its ID",
                (false, true) => "name its workspace there with --server-workspace",
                (false, false) => {
                    "name one by its ID, and its workspace there with --server-workspace"
                }
            };
            Err(Error::Invalid(format!(
                "the workspace lists {} entries for {what}: {}; {how}",
                several.len(),
                each.join(", ")
            )))
        }
    }
}

/// `atm workspace remove-project [WORKSPACE] PROJECT`.
fn remove_project(
    workspaces: &Workspaces,
    id: Option<&str>,
    target: &str,
    ctx: Context,
    cwd: &Path,
) -> Result<()> {
    let found = workspace(workspaces, id)?;
    if dry(
        ctx,
        &format!("remove {target} from the workspace {}", found.id()),
    ) {
        return Ok(());
    }
    let result = found.remove_project(target, cwd)?;
    if ctx.json {
        print_json(&result);
    } else {
        println!(
            "Removed from {}: {}",
            found.id(),
            describe_entry(&result.removed)
        );
    }
    Ok(())
}

/// `atm workspace prune [WORKSPACE]`.
fn prune(workspaces: &Workspaces, id: Option<&str>, ctx: Context) -> Result<()> {
    let found = workspace(workspaces, id)?;
    if dry(
        ctx,
        &format!(
            "remove the projects whose folder is gone from the workspace {}",
            found.id()
        ),
    ) {
        return Ok(());
    }
    let result = found.prune()?;
    if ctx.json {
        print_json(&result);
        return Ok(());
    }
    damaged_notice(found.id(), result.damaged.as_deref());
    let removed = result.removed;
    if removed.is_empty() {
        println!(
            "Nothing to prune: every project in {} is there.",
            found.id()
        );
    }
    for e in &removed {
        println!("Removed from {}: {}", found.id(), describe_entry(e));
    }
    Ok(())
}

/// `atm workspace list`.
fn list(workspaces: &Workspaces, ctx: Context) {
    let summary = workspaces.summary();
    if ctx.json {
        print_json(&summary);
        return;
    }
    let all = &summary.workspaces;
    let width = all
        .iter()
        .map(|w| w.id.as_str().chars().count())
        .max()
        .unwrap_or(0);
    for w in all {
        let id = &w.id;
        let opened = if *id == summary.recent && all.len() > 1 {
            "  (opened last)"
        } else {
            ""
        };
        // Its look, when it has one (ATM-839): icon, name, color
        let look: Vec<String> = [
            w.look.icon.clone(),
            w.look.name.as_ref().map(|n| format!("{n:?}")),
            w.look.color.clone(),
        ]
        .into_iter()
        .flatten()
        .collect();
        let look = if look.is_empty() {
            String::new()
        } else {
            format!("  {}", look.join(" "))
        };
        println!(
            "{id:<width$}  {}{look}{opened}",
            plural(w.projects, "project")
        );
    }
}

/// A remote entry in a line (ATM-1044): what it lists, and on which machine and its workspace there.
fn describe_remote(entry: &RemoteListEntry) -> String {
    let what = if entry.all {
        format!("all projects of {}", entry.workspace)
    } else {
        format!(
            "{}  {}",
            entry.id.as_ref().map_or("None", |id| id.as_str()),
            entry.name.as_deref().unwrap_or("None")
        )
    };
    format!(
        "{what}  on {} ({}, its workspace {})",
        entry.machine_name, entry.machine, entry.workspace
    )
}

/// `atm workspace projects [WORKSPACE]`: its projects here, then those it lists on other machines (ATM-1044).
fn projects(
    runtime: &atm_lib::AtmRuntime,
    workspaces: &Workspaces,
    id: Option<&str>,
    ctx: Context,
) -> Result<()> {
    let found = workspace(workspaces, id)?;
    let result = found.list_projects()?;
    let remote = remote_entries(&found.machine_groups(), &runtime.machines().list());
    if ctx.json {
        print_json(&WorkspaceProjects {
            listed: &result,
            remote: &remote,
        });
        return Ok(());
    }
    damaged_notice(found.id(), result.damaged.as_deref());
    let listed = result.projects;
    if listed.is_empty() && remote.is_empty() {
        if found.id().is_default() {
            println!(
                "No projects in default. `atm workspace add-project` adds this folder's; atm adds a project when it runs there."
            );
        } else {
            println!(
                "No projects in {0}. `atm workspace add-project {0} [FOLDER]` adds one.",
                found.id()
            );
        }
    }
    for e in &listed {
        let missing = if e.missing { "  (not found)" } else { "" };
        println!("{}{missing}", describe_entry(&e.entry));
    }
    for r in &remote {
        println!("{}", describe_remote(r));
    }
    Ok(())
}

/// `atm workspace projects --json`: its projects here as atm-lib lists them, and its remote entries (ATM-1044).
#[derive(Serialize)]
struct WorkspaceProjects<'a, T: Serialize> {
    #[serde(flatten)]
    listed: &'a T,
    remote: &'a [RemoteListEntry],
}

/// `atm workspace add-project --machine --json`: how many entries the workspace didn't list before.
#[derive(Serialize)]
struct RemoteProjectAddition<'a> {
    workspace: &'a WorkspaceId,
    machine: &'a MachineId,
    added: usize,
}

/// `atm workspace remove-project --machine --json` (ATM-1107): the entry removed, its project's ID on the machine, or
/// none for all of its workspace's.
#[derive(Serialize)]
struct RemoteProjectRemoval<'a> {
    workspace: &'a WorkspaceId,
    machine: &'a MachineId,
    server_workspace: &'a WorkspaceId,
    project: Option<&'a ProjectId>,
}

/// `atm workspace create --json`: the workspace, and whether it was made (false: it was there).
#[derive(Serialize)]
struct WorkspaceCreation<'a> {
    workspace: &'a str,
    created: bool,
}

/// `atm workspace delete --json`.
#[derive(Serialize)]
struct WorkspaceDeletion<'a> {
    workspace: &'a str,
    deleted: bool,
}

/// `atm workspace rename --json`: its new ID, and the one it had.
#[derive(Serialize)]
struct WorkspaceRename<'a> {
    workspace: &'a str,
    was: &'a str,
}

/// `atm workspace move --json`: the workspace moved, and the workspaces' order now.
#[derive(Serialize)]
struct WorkspaceOrder<'a> {
    workspace: &'a str,
    order: &'a [WorkspaceId],
}

#[cfg(test)]
mod tests;
