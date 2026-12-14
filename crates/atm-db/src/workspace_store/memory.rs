//! Workspaces in memory: for the unit tests of what reads and changes them (atm-lib's `Workspaces`, the front ends),
//! with no state folder.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use atm_common::{
    AccessRecord, MachineGroup, Order, ProjectEntry, ProjectId, Result, Revision, WorkspaceId,
    WorkspaceLook, WorkspaceRecord,
};

use super::{
    LookEdit, WorkspaceChangeReport, WorkspaceStore, accessed_first, check_deletable,
    check_renamable, display_order, entry_id, moved, taken, unknown,
};
use crate::memory::{Listeners, lock};
use crate::subscription::{OnChange, Subscription};

/// The workspaces, held in memory.
#[derive(Debug, Default)]
pub struct MemoryWorkspaceStore {
    state: Mutex<State>,
    listeners: Listeners,
}

#[derive(Debug)]
struct State {
    records: BTreeMap<WorkspaceId, WorkspaceRecord>,
    /// The order the user moved them into; those it doesn't name come after
    order: Vec<WorkspaceId>,
    access: AccessRecord,
    /// The write count at each workspace's last change: its revision
    revisions: HashMap<WorkspaceId, u64>,
    writes: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            records: BTreeMap::from([(WorkspaceId::default_workspace(), WorkspaceRecord::empty())]),
            order: Vec::new(),
            access: AccessRecord::default(),
            revisions: HashMap::new(),
            writes: 0,
        }
    }
}

impl State {
    /// Every workspace, `default` first and the rest by ID.
    fn all(&self) -> Vec<WorkspaceId> {
        let default = WorkspaceId::default_workspace();
        let mut all = vec![default.clone()];
        all.extend(self.records.keys().filter(|w| **w != default).cloned());
        all
    }

    fn written(&mut self, workspace: &WorkspaceId) {
        self.writes += 1;
        self.revisions.insert(workspace.clone(), self.writes);
    }
}

impl MemoryWorkspaceStore {
    /// Only `default`, with no projects.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With `workspace` there, listing `projects` and nothing else.
    #[must_use]
    pub fn with_projects(self, workspace: &WorkspaceId, projects: Vec<ProjectEntry>) -> Self {
        {
            let mut state = lock(&self.state);
            let mut record = WorkspaceRecord::empty();
            for entry in projects {
                record.add(entry);
            }
            state.records.insert(workspace.clone(), record);
            state.written(workspace);
        }
        self
    }

    /// Change the state, and tell the subscriptions when it says it changed.
    fn change<T>(&self, change: impl FnOnce(&mut State) -> Result<(T, bool)>) -> Result<T> {
        let (answer, changed) = change(&mut lock(&self.state))?;
        if changed {
            self.listeners.tell();
        }
        Ok(answer)
    }
}

impl WorkspaceStore for MemoryWorkspaceStore {
    fn workspaces(&self, order: Order) -> Vec<WorkspaceId> {
        let state = lock(&self.state);
        let shown = display_order(&state.all(), &state.order);
        match order {
            Order::Display => shown,
            Order::LastAccessed => {
                accessed_first(&shown, &state.access.workspaces(), |w| Some(w.clone()))
            }
        }
    }

    fn exists(&self, workspace: &WorkspaceId) -> bool {
        lock(&self.state).records.contains_key(workspace)
    }

    fn create(&self, workspace: &WorkspaceId) -> Result<bool> {
        self.change(|state| {
            if state.records.contains_key(workspace) {
                return Ok((false, false));
            }
            state
                .records
                .insert(workspace.clone(), WorkspaceRecord::empty());
            state.written(workspace);
            Ok((true, true))
        })
    }

    fn delete(&self, workspace: &WorkspaceId) -> Result<()> {
        check_deletable(workspace)?;
        self.change(|state| {
            state
                .records
                .remove(workspace)
                .ok_or_else(|| unknown(workspace))?;
            state.order.retain(|w| w != workspace);
            state.access.moved(workspace, None);
            state.revisions.remove(workspace);
            Ok(((), true))
        })
    }

    fn rename(&self, workspace: &WorkspaceId, new: &WorkspaceId) -> Result<()> {
        check_renamable(workspace, new)?;
        self.change(|state| {
            if !state.records.contains_key(workspace) {
                return Err(unknown(workspace));
            }
            if state.records.contains_key(new) {
                return Err(taken(new));
            }
            let record = state.records.remove(workspace).unwrap_or_default();
            state.records.insert(new.clone(), record);
            for w in &mut state.order {
                if w == workspace {
                    *w = new.clone();
                }
            }
            state.access.moved(workspace, Some(new));
            state.revisions.remove(workspace);
            state.written(new);
            Ok(((), true))
        })
    }

    fn move_before(
        &self,
        workspace: &WorkspaceId,
        before: Option<&WorkspaceId>,
    ) -> Result<Vec<WorkspaceId>> {
        self.change(|state| {
            let order = moved(display_order(&state.all(), &state.order), workspace, before)?;
            state.order.clone_from(&order);
            Ok((order, true))
        })
    }

    fn look(&self, workspace: &WorkspaceId) -> WorkspaceLook {
        lock(&self.state)
            .records
            .get(workspace)
            .map(WorkspaceRecord::look)
            .unwrap_or_default()
    }

    fn edit_look(&self, workspace: &WorkspaceId, edit: &LookEdit) -> Result<WorkspaceLook> {
        edit.check()?;
        self.change(|state| {
            let record = state
                .records
                .get_mut(workspace)
                .ok_or_else(|| unknown(workspace))?;
            edit.apply(record);
            let look = record.look();
            state.written(workspace);
            Ok((look, true))
        })
    }

    fn machine_groups(&self, workspace: &WorkspaceId) -> Vec<MachineGroup> {
        lock(&self.state)
            .records
            .get(workspace)
            .map(|r| r.machine_groups().to_vec())
            .unwrap_or_default()
    }

    fn projects(&self, workspace: &WorkspaceId, order: Order) -> Vec<ProjectEntry> {
        let state = lock(&self.state);
        let listed = state
            .records
            .get(workspace)
            .map(|r| r.projects().to_vec())
            .unwrap_or_default();
        match order {
            Order::Display => listed,
            Order::LastAccessed => {
                accessed_first(&listed, &state.access.projects_in(workspace), entry_id)
            }
        }
    }

    fn update(
        &self,
        workspace: &WorkspaceId,
        change: &mut dyn FnMut(&mut WorkspaceRecord) -> Result<bool>,
    ) -> Result<WorkspaceChangeReport> {
        self.change(|state| {
            let record = state
                .records
                .get(workspace)
                .ok_or_else(|| unknown(workspace))?;
            // Changed on a copy, so a change that fails keeps nothing
            let mut next = record.clone();
            let changed = change(&mut next)?;
            if changed {
                state.records.insert(workspace.clone(), next);
                state.written(workspace);
            }
            Ok((WorkspaceChangeReport::default(), changed))
        })
    }

    fn accessed(&self, workspace: &WorkspaceId, project: Option<&ProjectId>) -> Result<()> {
        let mut state = lock(&self.state);
        if !state.records.contains_key(workspace) {
            return Err(unknown(workspace));
        }
        state.access.open(workspace, project);
        Ok(())
    }

    fn revision(&self, workspace: &WorkspaceId) -> Option<Revision> {
        lock(&self.state)
            .revisions
            .get(workspace)
            .map(|writes| Revision::counted(*writes))
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        Ok(self.listeners.add(on_change))
    }
}
