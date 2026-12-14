//! The user's machines and the remote projects workspaces list on them (docs/remote-projects-design.md §2, §7): what
//! the app's machine commands and `atm machine` share. A machine is added with what reaches it over `ssh` (checked as
//! it comes in, atm-common's [`MachineHost`] and [`MachineUser`]), and removed from every workspace when it goes.
//! A machine's connection is opened here on first use ([`Machines::link`], ATM-1035), and its talking to corridor is
//! `remote`'s.

use std::num::NonZeroU16;
use std::sync::Arc;

use atm_common::machine::{check_machine_name, unknown_machine};
use atm_common::{
    Error, Machine, MachineHost, MachineId, MachineUser, Order, RemoteEntry, RemoteEntryKind,
    Result, WorkspaceId,
};

use crate::AtmRuntime;
use crate::Subscription;
use crate::remote::{
    LinkState, MachineLink, RemoteReply, RemoteRequest, call_failure, tell_states,
};

/// What reaches a machine over `ssh`, as the user typed it: user and port only when given, else `ssh`'s defaults and
/// `~/.ssh/config` apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineAddress {
    pub host: MachineHost,
    pub user: Option<MachineUser>,
    pub port: Option<NonZeroU16>,
}

/// What removing a machine did: the machine as it was, and the workspaces that listed projects on it.
#[derive(Debug, Clone, PartialEq)]
pub struct MachineRemoval {
    pub machine: Machine,
    pub workspaces: Vec<WorkspaceId>,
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

    /// Send `request` to `atm service` on the machine `id`, through its connection (opened if it isn't yet), and its
    /// answer: any status, a refusal's too, as a browser gets it.
    ///
    /// # Errors
    /// As [`Self::link`]; a request that can't be carried ([`RemoteRequest::call`]); the connection's failure, in the
    /// words of what the user can do about it ([`crate::remote::call_failure`]).
    pub async fn request(&self, id: &MachineId, request: RemoteRequest) -> Result<RemoteReply> {
        let call = request.call()?;
        let machine = self.get(id)?;
        let link = self.runtime.links().link(&machine)?;
        let reply = link.request(call).await;
        Ok(reply.map_err(|e| call_failure(machine.name(), &e))?.into())
    }

    /// Tell `tell` the state of the connection to the machine `id` now and at each change, until the subscription is
    /// dropped ([`crate::remote::tell_states`]); its connection is opened if it isn't yet.
    ///
    /// # Errors
    /// As [`Self::link`].
    pub fn watch_link(
        &self,
        id: &MachineId,
        tell: impl Fn(LinkState) + Send + 'static,
    ) -> Result<Subscription> {
        Ok(tell_states(self.link(id)?.states(), tell))
    }

    /// Add the machine at `address`, called `name` (its ID without one), known by an ID made from its host. The app
    /// adds one only once it answered (ATM-1036): this only keeps it.
    ///
    /// # Errors
    /// `Invalid` for a name that isn't one; the store.
    pub fn add(&self, address: &MachineAddress, name: Option<&str>) -> Result<Machine> {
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
        // Its connection closes once nothing holds it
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

    /// `workspace` no longer lists `kind` of the machine's workspace `server_workspace` on `machine`: whether it did.
    /// Nothing on the machine changes.
    ///
    /// # Errors
    /// `NotFound` for a workspace that isn't there; the store.
    pub fn remove_from_workspace(
        &self,
        workspace: &WorkspaceId,
        machine: &MachineId,
        server_workspace: &WorkspaceId,
        kind: RemoteEntryKind<'_>,
    ) -> Result<bool> {
        let mut removed = false;
        self.runtime
            .workspace_store()
            .update(workspace, &mut |record| {
                let gone = record.take_remote(machine, |e| {
                    e.workspace() == *server_workspace && e.kind() == Some(kind)
                });
                removed = !gone.is_empty();
                Ok(removed)
            })?;
        Ok(removed)
    }
}

#[cfg(test)]
mod tests;
