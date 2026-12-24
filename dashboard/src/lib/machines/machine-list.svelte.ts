import type { Machine, WorkspaceRemoteEntries } from '$generated/api';
import { machineFacts, machinesInUse, removeMachine, renameMachine, type MachineFacts } from '../api/machines';
import { machineUses, type MachineUse } from '../machine-uses';

class MachineList {
  machines = $state.raw<Machine[]>([]);
  #uses = $state.raw<WorkspaceRemoteEntries[]>([]);
  facts = $state.raw<Record<string, MachineFacts>>({});
  problem = $state<string | null>(null);
  notice = $state<string | null>(null);

  async load() {
    const listed = await machinesInUse();
    this.machines = listed.machines;
    this.#uses = listed.uses;
  }

  of(id: string): Machine | undefined {
    return this.machines.find((m) => m.id === id);
  }

  usesOf(id: string): MachineUse[] {
    return machineUses(this.#uses, id);
  }

  async ask(id: string) {
    const facts = await machineFacts(id);
    if (facts) this.facts = { ...this.facts, [id]: facts };
  }

  async rename(id: string, name: string): Promise<boolean> {
    const renamed = await renameMachine(id, name.trim());
    this.problem = renamed.ok ? null : renamed.message;
    await this.load();
    return renamed.ok;
  }

  async remove(id: string): Promise<string[] | null> {
    const removed = await removeMachine(id);
    this.problem = removed.ok ? null : removed.message;
    await this.load();
    return removed.ok ? removed.workspaces : null;
  }
}

export const machineList = new MachineList();
