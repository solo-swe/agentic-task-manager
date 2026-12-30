use std::num::NonZeroU16;
use std::sync::Arc;

use atm_common::dashboard::WHOAMI;
use atm_common::machine::{check_machine_name, unknown_machine};
use atm_common::{
    Error, Machine, MachineHost, MachineId, MachineOs, MachineUser, Order, ProjectId, RemoteEntry,
    RemoteEntryKey, Result, WorkspaceId,
};

use crate::remote::{
    LOSS_TOLD_WITHIN, LinkState, MachineLink, RemoteReply, RemoteRequest, RemoteWatch, after_loss,
    call_failure, call_failure_in, first_connection_failure, tell_states, tell_updates,
};
use crate::workspaces::{RemoteListEntry, remote_entries};
use crate::{AtmRuntime, OnChange, Subscription};
use atm_db::MachineStore;
use atm_protocol::{Call, Reply};

pub mod catalog;
pub mod suggestions;

use suggestions::{MachineSuggestion, SuggestionSource, ssh_config_hosts};

use catalog::{MachineWorkspace, all_listed, atm_version, projects_of, workspaces_of};

/// What reaches a machine over `ssh`, as the user typed it: user and port only when given, else `ssh`'s defaults and
/// `~/.ssh/config` apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineAddress {
    pub host: MachineHost,
    pub user: Option<MachineUser>,
    pub port: Option<NonZeroU16>,
}

/// What removing a machine did: the machine as it was, and the workspaces that listed projects on it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct MachineRemoval {
    pub machine: Machine,
    pub workspaces: Vec<WorkspaceId>,
}

/// A workspace's remote projects as its file lists them, each named by its machine's name.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct WorkspaceRemoteEntries {
    pub workspace: WorkspaceId,
    pub entries: Vec<RemoteListEntry>,
}

/// The machines, in the order they were added, and the workspaces here that list projects on them (ATM-1042).
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct MachineList {
    pub machines: Vec<Machine>,
    pub uses: Vec<WorkspaceRemoteEntries>,
}

/// What the Add machine dialog suggests for its host (ATM-1037).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct MachineSuggestionList {
    pub suggestions: Vec<MachineSuggestion>,
}

/// A machine's own workspaces, each with its projects, as the picker shows them (flow 2).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct MachineCatalog {
    pub workspaces: Vec<MachineWorkspace>,
}

/// What listing a machine's projects in a workspace here came to: how many it didn't list before (flow 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct RemoteAddition {
    pub added: usize,
}

/// What moving a remote project in its machine's group of a workspace came to: whether it moved (ATM-1092).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct RemoteProjectMove {
    pub moved: bool,
}

/// What removing a remote entry from a workspace came to: false when the workspace didn't list it (ATM-1107).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct RemoteEntryRemoval {
    pub removed: bool,
}

/// What adding a machine came to. A page reads it as `{"outcome": …, …fields}`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum MachineAddition {
    /// atm answered there, and the machine is kept: its version there (empty when it doesn't say)
    Added {
        machine: Box<Machine>,
        version: String,
    },
    /// Its host key isn't known yet: nothing is kept until the user confirms `fingerprint` and adds it again with it
    HostKeyUnknown { fingerprint: String },
}

/// One of a machine's projects the user chose, as the picker had it ([`catalog::MachineProject`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct ChosenProject {
    pub id: ProjectId,
    pub name: String,
    pub path: String,
}

/// What of a machine's workspace a workspace here lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteChoice {
    /// Every project it lists, now and later
    All,
    Projects(Vec<ChosenProject>),
}

/// The user's machines, in a runtime.
pub struct Machines<'a> {
    runtime: &'a AtmRuntime,
}

impl<'a> Machines<'a> {
    pub(crate) fn of(runtime: &'a AtmRuntime) -> Self {
        Self { runtime }
    }

    /// The machines, in the order they were added.
    #[must_use]
    pub fn list(&self) -> Vec<Machine> {
        self.runtime.machine_store().machines().machines().to_vec()
    }

    /// Each workspace here that lists remote projects, with them, in the workspaces' order (the Workspaces screen's
    /// machines, ATM-1042: which workspaces use a machine, and for what). Read from the workspaces' files only: no
    /// workspace is opened and no machine asked.
    #[must_use]
    pub fn uses(&self) -> Vec<WorkspaceRemoteEntries> {
        let store = self.runtime.workspace_store();
        let machines = self.list();
        store
            .workspaces(Order::Display)
            .into_iter()
            .filter_map(|workspace| {
                let entries = remote_entries(&store.machine_groups(&workspace), &machines);
                (!entries.is_empty()).then_some(WorkspaceRemoteEntries { workspace, entries })
            })
            .collect()
    }

    /// What the Add machine dialog suggests for its host (ATM-1037): the `Host` aliases of `~/.ssh/config` in the
    /// environment's home folder (its first [`suggestions::MAX_SSH_CONFIG`] bytes), but those a machine already has as
    /// its host. None when there is no home folder or no such file, or it can't be read.
    #[must_use]
    pub fn suggestions(&self) -> Vec<MachineSuggestion> {
        use std::io::Read;
        let Some(home) = self.runtime.environment().home_folder() else {
            return Vec::new();
        };
        let mut text = String::new();
        let read = std::fs::File::open(home.join(".ssh").join("config")).and_then(|file| {
            file.take(suggestions::MAX_SSH_CONFIG)
                .read_to_string(&mut text)
        });
        if read.is_err() {
            return Vec::new();
        }
        let machines = self.list();
        ssh_config_hosts(&text)
            .into_iter()
            .filter(|host| !machines.iter().any(|m| m.host().as_str() == host))
            .map(|host| MachineSuggestion {
                host,
                source: SuggestionSource::SshConfig,
            })
            .collect()
    }

    /// The ID of the machine the user named `given` (ATM-1056): its ID, or its name ([`by_id_or_name`]).
    ///
    /// # Errors
    /// `NotFound` when it names none; `Invalid` when it is the name of several, saying their IDs.
    pub fn named(&self, given: &str) -> Result<MachineId> {
        let machines = self.list();
        by_id_or_name(
            &machines,
            given,
            |m| m.id().as_str(),
            |m| Some(m.name()),
            "machines",
        )?
        .map(|m| m.id().clone())
        .ok_or_else(|| Error::NotFound(format!("no machine {given} (see `atm machine list`)")))
    }

    /// The machine `id`.
    ///
    /// # Errors
    /// `NotFound` when none is listed by it.
    pub fn get(&self, id: &MachineId) -> Result<Machine> {
        self.runtime
            .machine_store()
            .machines()
            .machine(id)
            .cloned()
            .ok_or_else(|| unknown_machine(id))
    }

    /// The connection to the machine `id`: the one open already, else one opened now, which starts connecting in the
    /// background (ATM-1035). A front end sends its remote projects' requests through it.
    ///
    /// # Errors
    /// `NotFound` when none is listed by it; `Refused` when this atm can't reach it ([`crate::remote::ssh_destination`]),
    /// or its connection can't start.
    pub fn link(&self, id: &MachineId) -> Result<Arc<dyn MachineLink>> {
        self.runtime.links().link(&self.get(id)?)
    }

    /// Connect to the machine `id` again now (a remote page's *Retry now*, docs/remote-projects-design.md §5.2): its
    /// connection is closed, once what holds it lets it go, and a new one opened, which starts connecting at once
    /// rather than at its next retry, or after a failure that doesn't retry by itself. Who watched the old one watches
    /// again.
    ///
    /// # Errors
    /// As [`Self::link`].
    pub fn retry(&self, id: &MachineId) -> Result<()> {
        let machine = self.get(id)?;
        let links = self.runtime.links();
        links.forget(machine.id());
        links.link(&machine).map(|_| ())
    }

    /// Send `request` to `atm service` on the machine `id`, through its connection (opened if it isn't yet), and its
    /// answer: any status, a refusal's too, as a browser gets it.
    ///
    /// # Errors
    /// As [`Self::link`]; a request that can't be carried ([`RemoteRequest::call`]); the connection's failure, in the
    /// words of what the user can do about it ([`crate::remote::call_failure`]); one lost under a connection that
    /// stopped, in the words of why it stopped (ATM-1054, [`crate::remote::call_failure_in`]). A reply too large for
    /// one message comes in pieces, each fetched in turn and the body gathered from them (ATM-1411); `Failed` when the
    /// machine answers a piece with anything else.
    pub async fn request(&self, id: &MachineId, request: RemoteRequest) -> Result<RemoteReply> {
        let call = request.call()?;
        let machine = self.get(id)?;
        let link = self.runtime.links().link(&machine)?;
        let (status, headers, reply, count, first) =
            match answered(&machine, link.as_ref(), call).await? {
                Reply::Pieces {
                    status,
                    headers,
                    reply,
                    count,
                    first,
                } => (status, headers, reply, count, first),
                whole => return RemoteReply::try_from(whole),
            };
        let mut body = first.into_bytes();
        for index in count.later() {
            match answered(&machine, link.as_ref(), Call::Piece { reply, index }).await? {
                Reply::Piece { body: piece } => body.extend(piece.into_bytes()),
                _ => {
                    return Err(Error::failed(
                        "the machine's answer: not the piece asked for",
                    ));
                }
            }
        }
        RemoteReply::of(status, headers, body)
    }

    /// Tell `tell` the state of the connection to the machine `id` now and at each change, until the subscription is
    /// dropped ([`crate::remote::tell_states`]); its connection is opened if it isn't yet. Each time it is connected,
    /// the system the machine says it runs is kept on it (ATM-1092: its header's icon, also while it is away).
    ///
    /// # Errors
    /// As [`Self::link`].
    pub fn watch_link(
        &self,
        id: &MachineId,
        tell: impl Fn(LinkState) + Send + 'static,
    ) -> Result<Subscription> {
        let link = self.link(id)?;
        let states = link.states();
        let store = self.runtime.shared_machine_store();
        let machine = id.clone();
        Ok(tell_states(states, move |state| {
            if state == LinkState::Connected
                && let Some(os) = link.os()
            {
                keep_os(&*store, &machine, os);
            }
            tell(state);
        }))
    }

    /// Be told by `on_change` of each change to what `watch` names on the machine `id` (ATM-1048), and once more after
    /// each reconnect, until the subscription is dropped ([`crate::remote::tell_updates`]); its connection is opened if
    /// it isn't yet. What the machine doesn't list ends it there unannounced: the page's reads say so.
    ///
    /// # Errors
    /// As [`Self::link`]; a connection that can't open one, in the words of what the user can do.
    ///
    /// # Panics
    /// Outside a tokio runtime.
    pub fn subscribe(
        &self,
        id: &MachineId,
        watch: &RemoteWatch,
        on_change: OnChange,
    ) -> Result<Subscription> {
        let subscription = watch.subscription()?;
        let machine = self.get(id)?;
        let link = self.runtime.links().link(&machine)?;
        let events = link
            .subscribe(subscription)
            .map_err(|e| call_failure(machine.name(), &e))?;
        Ok(tell_updates(events, on_change))
    }

    /// Add the machine at `address`, called `name` (its ID without one), once `atm service` there answers
    /// (docs/remote-access-design.md §5.3, flow 1): its connection is opened first, under the ID it will have, and only
    /// an answer from atm keeps it. `tell` is told the connection's states meanwhile (connecting, installing corridor's
    /// bridge there). A host key not seen before stops it with its fingerprint, keeping nothing: adding again
    /// `trusting` that fingerprint, once the user confirmed it, trusts the key and goes on. Without `trusting`, the
    /// connection is a new one, for what was typed now.
    ///
    /// # Errors
    /// `Invalid` for a name that isn't one, or a fingerprint no connection waits on; `Refused` for a machine this atm
    /// can't reach ([`crate::remote::ssh_destination`]); the connection's failure in words (atm not running there,
    /// authentication failed, a changed host key, the versions); `Failed` when what answered isn't atm; the store. None
    /// keeps anything.
    pub async fn add(
        &self,
        address: &MachineAddress,
        name: Option<&str>,
        trusting: Option<&str>,
        tell: impl Fn(LinkState) + Send + 'static,
    ) -> Result<MachineAddition> {
        if let Some(name) = name {
            check_machine_name(name)?;
        }
        let machine = self.unkept(address, name);
        let links = self.runtime.links();
        if trusting.is_none() {
            links.forget(machine.id());
        }
        let link = links.link(&machine)?;
        let _told = tell_states(link.states(), tell);
        if let Some(fingerprint) = trusting {
            link.trust_host_key(fingerprint).await.map_err(|e| {
                Error::Invalid(format!(
                    "no host key of {} waits for {fingerprint} to be confirmed ({e}): add it again",
                    machine.name()
                ))
            })?;
        }
        let whoami = RemoteRequest {
            method: "GET".into(),
            path: WHOAMI.trim_start_matches('/').into(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        let reply = match link.request(whoami.call()?).await {
            Err(::corridor::Error::HostKeyUnknown { fingerprint }) => {
                return Ok(MachineAddition::HostKeyUnknown { fingerprint });
            }
            Err(lost @ (::corridor::Error::LinkLost | ::corridor::Error::Canceled)) => {
                let now = after_loss(link.states(), LOSS_TOLD_WITHIN).await;
                links.forget(machine.id());
                return Err(first_connection_failure(machine.name(), &lost, &now));
            }
            Err(e) => {
                links.forget(machine.id());
                return Err(call_failure(machine.name(), &e));
            }
            Ok(reply) => match RemoteReply::try_from(reply) {
                Ok(reply) => reply,
                Err(e) => {
                    links.forget(machine.id());
                    return Err(e);
                }
            },
        };
        let Some(version) = atm_version(&reply) else {
            links.forget(machine.id());
            return Err(Error::failed(format!(
                "{} answered, but not as atm ({}): is atm service from this atm running there?",
                machine.name(),
                reply.status
            )));
        };
        let kept = self.keep(address, name)?;
        if kept.id() != machine.id() {
            links.forget(machine.id());
        }
        Ok(MachineAddition::Added {
            machine: Box::new(kept),
            version,
        })
    }

    fn unkept(&self, address: &MachineAddress, name: Option<&str>) -> Machine {
        let listed = self.runtime.machine_store().machines();
        let id = MachineId::from_host(&address.host, |id| listed.machine(id).is_some());
        Machine::new(
            id.clone(),
            name.unwrap_or(id.as_str()),
            address.host.clone(),
            address.user.clone(),
            address.port,
            self.runtime.clock().now(),
        )
    }

    /// The workspaces of `atm service` on the machine `id`, each with its projects, through its connection
    /// (docs/remote-access-design.md §5.3, flow 2), those `workspace` (here) lists marked.
    ///
    /// # Errors
    /// `NotFound` for a machine or a workspace that isn't there; as [`Self::request`]; `Failed` when the machine
    /// answers a read with an error.
    pub async fn catalog(
        &self,
        id: &MachineId,
        workspace: &WorkspaceId,
    ) -> Result<Vec<MachineWorkspace>> {
        let machine = self.get(id)?;
        let store = self.runtime.workspace_store();
        if !store.exists(workspace) {
            return Err(Error::NotFound(format!("no workspace {workspace}")));
        }
        let groups = store.machine_groups(workspace);
        let body = self.read(&machine, "api/v2/workspaces".into()).await?;
        let mut workspaces = Vec::new();
        for (theirs, name) in workspaces_of(&body) {
            let path = format!("api/v2/workspaces/{theirs}/projects");
            let body = self.read(&machine, path).await?;
            workspaces.push(MachineWorkspace {
                all_listed: all_listed(&groups, id, &theirs),
                projects: projects_of(&body, &groups, id, &theirs),
                id: theirs,
                name,
            });
        }
        Ok(workspaces)
    }

    async fn read(&self, machine: &Machine, path: String) -> Result<Vec<u8>> {
        let request = RemoteRequest {
            method: "GET".into(),
            path: path.clone(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        let reply = self.request(machine.id(), request).await?;
        if reply.status != 200 {
            return Err(Error::failed(format!(
                "{} answered {} to {path}",
                machine.name(),
                reply.status
            )));
        }
        Ok(reply.body)
    }

    /// `workspace` lists `choice` of the machine's workspace `server_workspace` on `machine` (flow 3): each project, or
    /// all of that workspace's, as one change of `workspace`. Nothing on the machine changes. How many entries it
    /// didn't list before.
    ///
    /// # Errors
    /// `NotFound` for a machine or a workspace that isn't there; `Invalid` for a project without a folder, or no
    /// project chosen; the store.
    pub fn add_projects(
        &self,
        workspace: &WorkspaceId,
        machine: &MachineId,
        server_workspace: &WorkspaceId,
        choice: &RemoteChoice,
    ) -> Result<usize> {
        self.get(machine)?;
        let at = self.runtime.clock().now();
        let entries = match choice {
            RemoteChoice::All => vec![RemoteEntry::all(server_workspace.clone(), at)],
            RemoteChoice::Projects(projects) if projects.is_empty() => {
                return Err(Error::Invalid("no project was chosen".into()));
            }
            RemoteChoice::Projects(projects) => projects
                .iter()
                .map(|p| {
                    if p.path.is_empty() {
                        return Err(Error::Invalid(format!("{} has no folder", p.id)));
                    }
                    Ok(RemoteEntry::project(
                        server_workspace.clone(),
                        p.id.clone(),
                        if p.name.is_empty() {
                            p.id.as_str()
                        } else {
                            &p.name
                        },
                        &p.path,
                        at,
                    ))
                })
                .collect::<Result<Vec<_>>>()?,
        };
        let mut added = 0;
        self.runtime
            .workspace_store()
            .update(workspace, &mut |record| {
                added = entries
                    .iter()
                    .filter(|entry| record.add_remote(machine, (*entry).clone()))
                    .count();
                Ok(added > 0)
            })?;
        Ok(added)
    }

    /// Keep the machine at `address`, called `name` (its ID without one), known by an ID made from its host, without
    /// connecting: [`Self::add`] keeps one this way once it answered, and a test seeds its machines with it.
    ///
    /// # Errors
    /// `Invalid` for a name that isn't one; the store.
    pub fn keep(&self, address: &MachineAddress, name: Option<&str>) -> Result<Machine> {
        if let Some(name) = name {
            check_machine_name(name)?;
        }
        let at = self.runtime.clock().now();
        let mut added = Err(Error::failed("the machine wasn't added".to_string()));
        self.runtime.machine_store().update(&mut |record| {
            let id = MachineId::from_host(&address.host, |id| record.machine(id).is_some());
            let machine = Machine::new(
                id.clone(),
                name.unwrap_or(id.as_str()),
                address.host.clone(),
                address.user.clone(),
                address.port,
                at,
            );
            record.add(machine.clone())?;
            added = Ok(machine);
            Ok(())
        })?;
        added
    }

    /// The machine `id` is called `name` now.
    ///
    /// # Errors
    /// `Invalid` for a name that isn't one, `NotFound`, the store.
    pub fn rename(&self, id: &MachineId, name: &str) -> Result<Machine> {
        check_machine_name(name)?;
        let mut renamed = Err(unknown_machine(id));
        self.runtime.machine_store().update(&mut |record| {
            let machine = record.machine_mut(id)?;
            machine.rename(name);
            renamed = Ok(machine.clone());
            Ok(())
        })?;
        renamed
    }

    /// Remove the machine `id`: first its projects from every workspace, then the machine, so no workspace is left
    /// naming a machine that isn't listed. Nothing on the machine changes.
    ///
    /// # Errors
    /// `NotFound` (nothing changed), the store.
    pub fn remove(&self, id: &MachineId) -> Result<MachineRemoval> {
        self.get(id)?;
        let store = self.runtime.workspace_store();
        let mut workspaces = Vec::new();
        for workspace in store.workspaces(Order::Display) {
            let mut listed = false;
            store.update(&workspace, &mut |record| {
                listed = !record.take_remote(id, |_| true).is_empty();
                Ok(listed)
            })?;
            if listed {
                workspaces.push(workspace);
            }
        }
        let mut removed = Err(unknown_machine(id));
        self.runtime.machine_store().update(&mut |record| {
            removed = Ok(record.remove(id)?);
            Ok(())
        })?;
        self.runtime.links().forget(id);
        Ok(MachineRemoval {
            machine: removed?,
            workspaces,
        })
    }

    /// `workspace` lists `entry` of the machine `machine`, unless it lists the same already: whether it was added.
    ///
    /// # Errors
    /// `NotFound` for a machine or a workspace that isn't there; `Invalid` for an entry that lists nothing this atm
    /// knows; the store.
    pub fn add_to_workspace(
        &self,
        workspace: &WorkspaceId,
        machine: &MachineId,
        entry: &RemoteEntry,
    ) -> Result<bool> {
        self.get(machine)?;
        if entry.kind().is_none() {
            return Err(Error::Invalid(
                "a remote entry lists one project, by its folder, or all of a workspace's".into(),
            ));
        }
        let mut added = false;
        self.runtime
            .workspace_store()
            .update(workspace, &mut |record| {
                added = record.add_remote(machine, entry.clone());
                Ok(added)
            })?;
        Ok(added)
    }

    /// `workspace` no longer lists the entry `key` names in the machine's workspace `server_workspace` on `machine`
    /// (ATM-1107: a project by its ID there, or all of that workspace's): whether it did. Nothing on the machine
    /// changes, and the machine stays listed; its group goes with its last entry.
    ///
    /// # Errors
    /// `NotFound` for a workspace that isn't there; the store.
    pub fn remove_from_workspace(
        &self,
        workspace: &WorkspaceId,
        machine: &MachineId,
        server_workspace: &WorkspaceId,
        key: RemoteEntryKey<'_>,
    ) -> Result<bool> {
        let mut removed = false;
        self.runtime
            .workspace_store()
            .update(workspace, &mut |record| {
                let gone = record.take_remote(machine, |e| e.has_key(server_workspace, key));
                removed = !gone.is_empty();
                Ok(removed)
            })?;
        Ok(removed)
    }

    /// In `workspace`, the project `project` of the machine's workspace `server_workspace` on `machine` just before
    /// its project `before` there, or after that workspace's last without one (ATM-1092: a remote project moves only
    /// within its machine's group). Whether it moved; nothing on the machine changes.
    ///
    /// # Errors
    /// `NotFound` for a workspace that isn't there, or either project not listed as one of that machine workspace's;
    /// `Invalid` for `before` the project itself; the store. A refusal writes nothing.
    pub fn move_in_workspace(
        &self,
        workspace: &WorkspaceId,
        machine: &MachineId,
        server_workspace: &WorkspaceId,
        project: &ProjectId,
        before: Option<&ProjectId>,
    ) -> Result<bool> {
        let mut moved = false;
        self.runtime
            .workspace_store()
            .update(workspace, &mut |record| {
                moved = record.move_remote(machine, server_workspace, project, before)?;
                Ok(moved)
            })?;
        Ok(moved)
    }
}

async fn answered(machine: &Machine, link: &dyn MachineLink, call: Call) -> Result<Reply> {
    match link.request(call).await {
        Ok(reply) => Ok(reply),
        Err(lost @ (::corridor::Error::LinkLost | ::corridor::Error::Canceled)) => {
            let now = after_loss(link.states(), LOSS_TOLD_WITHIN).await;
            Err(call_failure_in(machine.name(), &lost, &now))
        }
        Err(e) => Err(call_failure(machine.name(), &e)),
    }
}

fn keep_os(store: &dyn MachineStore, id: &MachineId, os: MachineOs) {
    if store.machines().machine(id).and_then(Machine::os) == Some(os) {
        return;
    }
    let _ = store.update(&mut |record| {
        record.machine_mut(id)?.set_os(os);
        Ok(())
    });
}

/// The one of `items` the user named `given` (ATM-1056: a machine, or a machine's project): the one whose ID it is,
/// else the one whose name it is, case aside; none when it names none. `what` names the items in a refusal.
///
/// # Errors
/// `Invalid` when it is the name of several, saying their IDs, to name one by.
pub fn by_id_or_name<'a, T>(
    items: &'a [T],
    given: &str,
    id: impl Fn(&T) -> &str,
    name: impl Fn(&T) -> Option<&str>,
    what: &str,
) -> Result<Option<&'a T>> {
    if let Some(found) = items.iter().find(|item| id(item) == given) {
        return Ok(Some(found));
    }
    let wanted = given.to_lowercase();
    let named: Vec<&T> = items
        .iter()
        .filter(|item| name(item).is_some_and(|n| n.to_lowercase() == wanted))
        .collect();
    match named.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(*one)),
        several => {
            let ids: Vec<&str> = several.iter().map(|item| id(item)).collect();
            Err(Error::Invalid(format!(
                "{given} is the name of {} {what}: {}; name one by its ID",
                several.len(),
                ids.join(", ")
            )))
        }
    }
}

#[cfg(test)]
mod tests;
