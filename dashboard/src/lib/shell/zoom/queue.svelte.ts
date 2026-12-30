import { appTabs } from '../../app-tabs.svelte';
import { currentAddress, navigate } from '../../navigation';
import { needsYouQueue, nextInQueue, onStop, type QueueItem } from '../../needs-you-queue';
import type { ShellMode } from '../../project-switcher';
import { dashboard } from '../../state.svelte';

/** What waits for you in the workspace shown, as queue mode walks it (needs-you-queue.ts) */
export function pageQueue(): QueueItem[] {
  return needsYouQueue(
    dashboard.workspace,
    dashboard.projects.filter((p) => !p.missing).map((p) => ({ id: p.id, summary: p.summary ?? null })),
    dashboard.needsYouChoice,
  );
}

/** A walk through the queue (ATM-1418): the page it was started from, the tab it walks in, and the stops done or
 * skipped since. The walk alone moves the window while it lasts: wherever else the window goes, it ends (`follow`) */
export class QueueWalk {
  from = $state<string | null>(null);
  passed = $state<string[]>([]);
  tab = $state<string | null>(null);
  #going: string | null = null;

  get mode(): ShellMode {
    return this.from === null ? 'pages' : 'queue';
  }

  /** The stop shown: the first of the queue not done or skipped */
  get stop(): QueueItem | null {
    return this.from === null ? null : nextInQueue(pageQueue(), this.passed);
  }

  start() {
    const first = nextInQueue(pageQueue(), []);
    if (!first) return;
    this.from = currentAddress();
    this.passed = [];
    this.tab = appTabs.active;
    this.#go(first.address);
  }

  /**
   * The window shows `address` in tab `active`. Anywhere the walk didn't take it ends the walk, where the window is:
   * another tab (Hakan, CR-651), Back or its key, a link (ATM-1464). The one way out besides `leave`
   */
  follow(active: string, address: string) {
    if (this.from === null) return;
    if (active !== this.tab) return this.#end();
    if (this.#going !== null) {
      if (onStop(address, this.#going)) this.#going = null;
      return;
    }
    const stop = this.stop;
    if (!stop || !onStop(address, stop.address)) this.#end();
  }

  #go(address: string) {
    this.#going = address;
    navigate(address);
  }

  #end() {
    this.from = null;
    this.passed = [];
    this.tab = null;
    this.#going = null;
  }

  /** The stop shown passed (done or skipped): on to the next, or back where the walk started after the last */
  pass() {
    const stop = this.stop;
    if (!stop) return this.leave();
    this.passed = [...this.passed, stop.address];
    const next = this.stop;
    if (next) this.#go(next.address);
    else this.leave();
  }

  leave() {
    const from = this.from;
    this.#end();
    if (from !== null) navigate(from);
  }
}

export const queueWalk = new QueueWalk();
