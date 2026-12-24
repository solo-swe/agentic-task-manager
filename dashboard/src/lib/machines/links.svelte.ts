// The connections of the machines the workspace's remote projects are on (docs/remote-projects-design.md §5.2,
// ATM-1039): each one's state as the app tells it, for the pages to show, and the transport told whether it is
// connected (a write waits for it: api/remote.ts). *Retry now* connects again, and moves `generation` on, so what
// watched the old connection watches the new one.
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
  /** Each watched machine's connection, by machine ID */
  states = $state.raw<Record<string, MachineLink>>({});
  /** Moves on at each Retry now: the watches start again, on the new connection */
  generation = $state(0);
  /** Why the last Retry now failed, until the next */
  problem = $state<string | null>(null);
  /** How each machine's change API fits this page's, as its atm last said (ATM-1196); none before it answers */
  fits = $state.raw<Record<string, ApiFit>>({});

  /** Watch machines `machines`, until the function returned */
  watch(machines: readonly string[]): () => void {
    const ends = machines.map((machine) =>
      watchMachine(machine, (notice) => {
        const connected = notice.state.kind === 'connected';
        const before = this.states[notice.machine]?.state.kind;
        setMachineConnected(notice.machine, connected);
        // Each new connection: what atm there speaks (ATM-1196), so its changes wait when it doesn't fit this app's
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

  /** Ask atm on `machine` which change API it speaks: kept when it answers */
  async #askApi(machine: string) {
    const facts = await machineFacts(machine);
    if (!facts) return;
    setMachineApi(machine, facts.api);
    this.fits = { ...this.fits, [machine]: facts.api === null ? 'server-older' : apiFit(facts.api) };
  }

  /** Whether atm on `machine` answers the page's queries as this page asks them: its change API known to fit this
   * page's (ATM-1241: an older one doesn't page the tasks) */
  speaksOurs(machine: string): boolean {
    return this.fits[machine] === 'compatible';
  }

  /** Machine `machine`'s connection, when told */
  of(machine: string): MachineLink | undefined {
    return this.states[machine];
  }

  /** *Retry now*: a new connection to `machine`, watched again */
  async retry(machine: string) {
    const retried = await retryMachine(machine);
    this.problem = retried.ok ? null : retried.message;
    this.generation += 1;
  }
}

export const machineLinks = new MachineLinks();
