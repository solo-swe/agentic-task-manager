//! `atm machine`: the user's machines, whose projects a workspace here can list (docs/remote-projects-design.md §8,
//! ATM-1044), through the same atm-lib calls as the app's commands (`Machines`). A machine is added once atm answers
//! there, an unknown host key's fingerprint confirmed on the terminal first; its projects are read through its
//! connection. The user's to run: no skill pre-approves them.

use std::num::NonZeroU16;
use std::sync::{Arc, Mutex};

use atm_common::machine::MachineRoute;
use atm_common::{Error, Machine, MachineHost, MachineId, MachineUser, Result, WorkspaceId};
use atm_lib::machines::{MachineAddition, MachineAddress, WorkspaceRemoteEntries};
use atm_lib::remote::LinkState;
use atm_lib::workspaces::RemoteListEntry;
use clap::Subcommand;
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// The machine commands.
#[derive(Debug, Subcommand)]
pub enum MachineCommand {
    /// List the machines: each one's host, route and the workspaces that list its projects.
    List,
    /// Add a machine reached over SSH, once atm answers there: an unknown host key's fingerprint is confirmed here
    /// first, and a tailnet's approval page is printed to open.
    Add {
        /// Its host: a name, an address or a ~/.ssh/config alias
        host: String,
        /// The user to log in as (default: ssh's)
        #[arg(long)]
        user: Option<String>,
        /// The SSH port (default: ssh's)
        #[arg(long)]
        port: Option<u16>,
        /// What to call it (default: its ID, from its host)
        #[arg(long)]
        name: Option<String>,
    },
    /// A machine's atm workspaces and their projects, read through its connection; those a workspace here lists
    /// marked.
    Projects {
        /// The machine: its ID or its name
        machine: String,
        /// The workspace here whose entries are marked (default: `default`)
        #[arg(long)]
        workspace: Option<String>,
    },
    /// Call a machine something else.
    Rename {
        /// The machine: its ID or its name
        machine: String,
        /// What to call it
        name: String,
    },
    /// Remove a machine, and its projects from every workspace here. Nothing on the machine changes.
    Remove {
        /// The machine: its ID or its name
        machine: String,
    },
}

/// Run a machine command in `folder`, on the user's machines; `confirm` asks the user a yes-or-no question (the
/// terminal's, [`crate::terminal_question::ask`]).
///
/// # Errors
/// What atm-lib refuses: no such machine or workspace, a host, user, port or name that isn't one, a machine this atm
/// can't reach, a failed connection (in the words of what to do), something other than atm answering there; a host
/// key the user didn't confirm; atm's configuration.
pub fn run(
    command: MachineCommand,
    ctx: Context,
    folder: &WorkingFolder,
    confirm: &mut dyn FnMut(&str) -> bool,
) -> Result<()> {
    let runtime = folder.runtime()?;
    match command {
        MachineCommand::List => {
            list(runtime, ctx);
            Ok(())
        }
        MachineCommand::Add {
            host,
            user,
            port,
            name,
        } => {
            let address = MachineAddress {
                host: MachineHost::parse(&host)?,
                user: user.as_deref().map(MachineUser::parse).transpose()?,
                port: port
                    .map(|p| {
                        NonZeroU16::new(p)
                            .ok_or_else(|| Error::Invalid("--port 0 isn't a port".into()))
                    })
                    .transpose()?,
            };
            let called = name.clone().unwrap_or_else(|| host.clone());
            if ctx.dry(&format!(
                "connect to {called} and add it once atm answers there"
            )) {
                return Ok(());
            }
            add(runtime, &address, name.as_deref(), &called, ctx, confirm)
        }
        MachineCommand::Projects { machine, workspace } => {
            projects(runtime, &machine, workspace.as_deref(), ctx)
        }
        MachineCommand::Rename { machine, name } => {
            let machine = runtime.machines().named(&machine)?;
            if ctx.dry(&format!("call the machine {machine} {name}")) {
                return Ok(());
            }
            let renamed = runtime.machines().rename(&machine, &name)?;
            if ctx.json {
                print_json(&renamed);
            } else {
                println!("The machine {machine} is called {} now.", renamed.name());
            }
            Ok(())
        }
        MachineCommand::Remove { machine } => remove(runtime, &machine, ctx),
    }
}

/// `atm machine projects MACHINE [--workspace W]`.
fn projects(
    runtime: &atm_lib::AtmRuntime,
    machine: &str,
    workspace: Option<&str>,
    ctx: Context,
) -> Result<()> {
    let workspace = WorkspaceId::parse(workspace.unwrap_or("default"))?;
    let machine = runtime.machines().named(machine)?;
    let workspaces = block_on(runtime.machines().catalog(&machine, &workspace))?;
    if ctx.json {
        print_json(&MachineCatalog {
            machine: &machine,
            workspaces: &workspaces,
        });
        return Ok(());
    }
    let name = runtime.machines().get(&machine)?.name().to_string();
    for w in &workspaces {
        let shown = w.name.as_deref().unwrap_or(w.id.as_str());
        let all = if w.all_listed {
            format!("  (all listed in {workspace})")
        } else {
            String::new()
        };
        println!("{name}: {shown}{all}");
        if w.projects.is_empty() {
            println!("  no projects");
        }
        for p in &w.projects {
            let mark = match (p.missing, p.listed) {
                (true, _) => "  (missing there)",
                (false, true) => "  (listed)",
                (false, false) => "",
            };
            println!("  {}  {}  {}{mark}", p.id, p.name, p.path);
        }
    }
    Ok(())
}

/// `atm machine remove MACHINE`.
fn remove(runtime: &atm_lib::AtmRuntime, machine: &str, ctx: Context) -> Result<()> {
    let machine = runtime.machines().named(machine)?;
    if ctx.dry(&format!(
        "remove the machine {machine}, and its projects from every workspace"
    )) {
        return Ok(());
    }
    let removed = runtime.machines().remove(&machine)?;
    if ctx.json {
        print_json(&MachineRemovalAnswer {
            machine: &removed.machine,
            workspaces: &removed.workspaces,
        });
        return Ok(());
    }
    let name = removed.machine.name();
    if removed.workspaces.is_empty() {
        println!("Removed {name}. Nothing on {name} changed.");
    } else {
        let from: Vec<&str> = removed.workspaces.iter().map(WorkspaceId::as_str).collect();
        println!(
            "Removed {name}, and its projects from {}. Nothing on {name} changed.",
            from.join(", ")
        );
    }
    Ok(())
}

/// `work` run to its end on a runtime of its own, as atm-lib's connections are tokio's.
///
/// # Errors
/// `work`'s.
pub fn block_on<T>(work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Error::failed(format!("can't start atm's connections: {e}")))?
        .block_on(work)
}

/// A line of what the connection is doing, as its words say; an approval's page to open with it.
fn state_line(state: &LinkState, machine: &str) -> Option<String> {
    let words = state.words(machine)?;
    Some(match state {
        LinkState::AwaitingApproval { url } => format!("{words}: {url}"),
        _ => words,
    })
}

/// `atm machine add`: connect, the host key confirmed when it is new, and keep the machine once atm answers.
fn add(
    runtime: &atm_lib::AtmRuntime,
    address: &MachineAddress,
    name: Option<&str>,
    called: &str,
    ctx: Context,
    confirm: &mut dyn FnMut(&str) -> bool,
) -> Result<()> {
    block_on(async {
        let machines = runtime.machines();
        let mut trusting: Option<String> = None;
        // Each state's words once, as it changes (across both tries), on stderr: what is printed on stdout is the
        // result
        let last: Arc<Mutex<Option<String>>> = Arc::default();
        loop {
            let last = Arc::clone(&last);
            let machine = called.to_string();
            let quiet = ctx.json;
            let tell = move |state: LinkState| {
                let line = state_line(&state, &machine);
                let mut last = last
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if line.is_some() && *last != line && !quiet {
                    crate::output::err(&format!("{}\n", line.as_deref().unwrap_or_default()));
                }
                *last = line;
            };
            match machines
                .add(address, name, trusting.as_deref(), tell)
                .await?
            {
                MachineAddition::Added { machine, version } => {
                    if ctx.json {
                        print_json(&MachineAdded {
                            machine: &machine,
                            version: &version,
                        });
                    } else {
                        println!(
                            "Added {} ({}): atm {version} answered there. `atm workspace add-project --machine {} --all` lists its projects in a workspace.",
                            machine.name(),
                            machine.id(),
                            machine.id()
                        );
                    }
                    return Ok(());
                }
                MachineAddition::HostKeyUnknown { fingerprint } => {
                    if trusting.is_some() {
                        return Err(Error::failed(format!(
                            "{called}'s host key changed while it was being confirmed: add it again"
                        )));
                    }
                    let question = format!(
                        "{called}'s host key isn't known yet. Its fingerprint is {fingerprint}: is it the one {called} shows (ssh-keygen -lf on its host key)? [y/N] "
                    );
                    if !confirm(&question) {
                        return Err(Error::Refused(format!(
                            "{called}'s host key wasn't confirmed: nothing was added"
                        )));
                    }
                    trusting = Some(fingerprint);
                }
            }
        }
    })
}

/// A machine's route, as the list shows it.
fn route_name(machine: &Machine) -> &'static str {
    match machine.route() {
        Some(MachineRoute::Ssh) => "ssh",
        None => "another route",
    }
}

/// Where a machine is reached: `me@build-box.lan:2222`, a user and a port only when given.
fn address_of(machine: &Machine) -> String {
    let at = machine.user().map_or_else(
        || machine.host().as_str().to_string(),
        |user| format!("{}@{}", user.as_str(), machine.host().as_str()),
    );
    machine
        .port()
        .map_or(at.clone(), |port| format!("{at}:{port}"))
}

/// What a workspace lists of a machine, in words: `ATM, LAB`, `all projects`, `all projects of games`.
fn listed_projects(entries: &[&RemoteListEntry]) -> String {
    let mut named: Vec<String> = Vec::new();
    for e in entries {
        let shown = if e.all {
            if e.workspace.is_default() {
                "all projects".to_string()
            } else {
                format!("all projects of {}", e.workspace)
            }
        } else {
            e.name
                .clone()
                .or_else(|| e.id.as_ref().map(ToString::to_string))
                .unwrap_or_else(|| "a project".into())
        };
        if !named.contains(&shown) {
            named.push(shown);
        }
    }
    named.join(", ")
}

/// The workspaces that list projects on `machine`, each with which: `work (ATM, LAB)`.
fn uses_of(uses: &[WorkspaceRemoteEntries], machine: &MachineId) -> Vec<String> {
    uses.iter()
        .filter_map(|u| {
            let entries: Vec<&RemoteListEntry> =
                u.entries.iter().filter(|e| e.machine == *machine).collect();
            (!entries.is_empty())
                .then(|| format!("{} ({})", u.workspace, listed_projects(&entries)))
        })
        .collect()
}

/// `atm machine list`.
fn list(runtime: &atm_lib::AtmRuntime, ctx: Context) {
    let machines = runtime.machines();
    let listed = machines.list();
    let uses = machines.uses();
    if ctx.json {
        print_json(&MachineList {
            machines: &listed,
            uses: &uses,
        });
        return;
    }
    if listed.is_empty() {
        println!("No machines. `atm machine add <host>` adds one reached over SSH.");
    }
    for m in &listed {
        let workspaces = uses_of(&uses, m.id());
        let listing = if workspaces.is_empty() {
            "in no workspace".to_string()
        } else {
            format!("in {}", workspaces.join("; "))
        };
        println!(
            "{}  {}  {}  {}  {listing}",
            m.id(),
            m.name(),
            route_name(m),
            address_of(m)
        );
    }
}

/// `atm machine list --json`: the machines, and the workspaces that list projects on them.
#[derive(Serialize)]
struct MachineList<'a> {
    machines: &'a [Machine],
    uses: &'a [WorkspaceRemoteEntries],
}

/// `atm machine add --json`: the machine kept, and atm's version there.
#[derive(Serialize)]
struct MachineAdded<'a> {
    machine: &'a Machine,
    version: &'a str,
}

/// `atm machine projects --json`: the machine's workspaces, each with its projects.
#[derive(Serialize)]
struct MachineCatalog<'a> {
    machine: &'a MachineId,
    workspaces: &'a [atm_lib::machines::catalog::MachineWorkspace],
}

/// `atm machine remove --json`: the machine as it was, and the workspaces that listed projects on it.
#[derive(Serialize)]
struct MachineRemovalAnswer<'a> {
    machine: &'a Machine,
    workspaces: &'a [WorkspaceId],
}

#[cfg(test)]
mod tests;
