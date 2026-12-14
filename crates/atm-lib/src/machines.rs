//! The user's machines and the remote projects workspaces list on them (docs/remote-projects-design.md §2, §7): what
//! the app's machine commands and `atm machine` share. A machine is added with what reaches it over `ssh` (checked as
//! it comes in, atm-common's [`MachineHost`] and [`MachineUser`]), and removed from every workspace when it goes.
//! Connecting to a machine is corridor's, in the app (ATM-1035); nothing here reaches the network.

use std::num::NonZeroU16;

use atm_common::machine::{check_machine_name, unknown_machine};
use atm_common::{
    Error, Machine, MachineHost, MachineId, MachineUser, Order, RemoteEntry, RemoteEntryKind,
    Result, WorkspaceId,
};

use crate::AtmRuntime;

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
