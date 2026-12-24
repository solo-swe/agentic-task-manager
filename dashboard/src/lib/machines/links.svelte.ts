import type { LinkState } from '$generated/api';
import { machineFacts, retryMachine, watchMachine } from '../api/machines';
import { setMachineApi, setMachineConnected } from '../api/remote';
import { apiFit, type ApiFit } from '../api-version';

/** A machine's connection as last told: its state, the words for it, and when it was told (ms; a retry's time is
 * counted from it, ATM-1055) */
export interface MachineLink {
  state: LinkState;
  words: string | null;
  toldAt: number;
}

class MachineLinks {
  states = $state.raw<Record<string, MachineLink>>({});
  generation = $state(0);
  problem = $state<string | null>(null);
  fits = $state.raw<Record<string, ApiFit>>({});

  watch(machines: readonly string[]): () => void {
    const ends = machines.map((machine) =>
      watchMachine(machine, (notice) => {
        const connected = notice.state.kind === 'connected';
        const before = this.states[notice.machine]?.state.kind;
        setMachineConnected(notice.machine, connected);
        if (connected && before !== 'connected') void this.#askApi(notice.machine);
        this.states = {
          ...this.states,
          [notice.machine]: { state: notice.state, words: notice.words, toldAt: Date.now() },
        };
      }),
    );
    return () => {
      for (const end of ends) end();
    };
  }

  async #askApi(machine: string) {
    const facts = await machineFacts(machine);
    if (!facts) return;
    setMachineApi(machine, facts.api);
    this.fits = { ...this.fits, [machine]: facts.api === null ? 'server-older' : apiFit(facts.api) };
  }

  of(machine: string): MachineLink | undefined {
    return this.states[machine];
  }

  async retry(machine: string) {
    const retried = await retryMachine(machine);
    this.problem = retried.ok ? null : retried.message;
    this.generation += 1;
  }
}

export const machineLinks = new MachineLinks();
