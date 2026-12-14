// What the Add machine dialog is opened for (docs/remote-projects-design.md §3.1, ATM-1038): a machine only (the
// Workspaces screen's Add a machine), a machine for a workspace here (Add project's From another machine…: once it
// answers, its projects are chosen for that workspace), or the projects of a machine added before (Add project's
// machines list: straight to choosing them).

import { dashboard } from '../state.svelte';

/** A machine already added, by its ID and what the user calls it */
export interface ChosenMachine {
  id: string;
  name: string;
}

/** The workspace here projects are added to, and the machine whose projects are chosen; each none when not given */
export interface MachineDialogTarget {
  workspace: string | null;
  machine: ChosenMachine | null;
}

export const machineDialog = $state<MachineDialogTarget>({ workspace: null, machine: null });

/** Opens the Add machine dialog for `target` (nothing given: a machine only) */
export function openAddMachine(target: Partial<MachineDialogTarget> = {}) {
  machineDialog.workspace = target.workspace ?? null;
  machineDialog.machine = target.machine ?? null;
  dashboard.openDialog('add-machine');
}
