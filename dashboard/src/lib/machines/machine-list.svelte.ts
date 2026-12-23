// The Workspaces screen's machines (docs/remote-projects-design.md §4, §6, ATM-1042): the user's machines and the
// workspaces using them, as the app lists them; what atm on each says of itself once it is connected; and the screen's
// actions, Rename and Remove machine, each followed by the list as it is now.
import type { Machine, WorkspaceRemoteEntries } from '$generated/api';
import { machineFacts, machinesInUse, removeMachine, renameMachine, type MachineFacts } from '../api/machines';
import { machineUses, type MachineUse } from '../machine-uses';

class MachineList {
  /** The machines, in the order they were added */
  machines = $state.raw<Machine[]>([]);
  /** `list_machines`' `uses`, as the app said it */
  #uses = $state.raw<WorkspaceRemoteEntries[]>([]);
  /** What atm on each machine said of itself, by machine ID, once asked */
  facts = $state.raw<Record<string, MachineFacts>>({});
  /** Why the last action failed, until the next */
  problem = $state<string | null>(null);
  /** What the last removal did, for the screen to say once the machine is gone */
  notice = $state<string | null>(null);

  /** The list as the app has it now */
  async load() {
    const listed = await machinesInUse();
    this.machines = listed.machines;
    this.#uses = listed.uses;
  }

  /** Machine `id`, when listed */
  of(id: string): Machine | undefined {
    return this.machines.find((m) => m.id === id);
  }

  /** The workspaces that list projects on machine `id` */
  usesOf(id: string): MachineUse[] {
    return machineUses(this.#uses, id);
  }

  /** Ask atm on machine `id` what it is (once it is connected): kept when it answers */
  async ask(id: string) {
    const facts = await machineFacts(id);
    if (facts) this.facts = { ...this.facts, [id]: facts };
  }

  /** Machine `id` called `name` now: whether it is */
  async rename(id: string, name: string): Promise<boolean> {
    const renamed = await renameMachine(id, name.trim());
    this.problem = renamed.ok ? null : renamed.message;
    await this.load();
    return renamed.ok;
  }

  /** Machine `id` removed, from every workspace first, at once (§4: nothing on the machine changes, and adding it back
   * is one step): the workspaces that listed it, or null when it wasn't removed */
  async remove(id: string): Promise<string[] | null> {
    const removed = await removeMachine(id);
    this.problem = removed.ok ? null : removed.message;
    await this.load();
    return removed.ok ? removed.workspaces : null;
  }
}

export const machineList = new MachineList();
