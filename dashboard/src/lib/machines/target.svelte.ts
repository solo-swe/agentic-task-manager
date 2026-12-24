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
