import { appTabs } from '../../app-tabs.svelte';
import { currentAddress, navigate } from '../../navigation';
import { needsYouQueue, nextInQueue, type QueueItem } from '../../needs-you-queue';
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
 * skipped since */
export class QueueWalk {
  from = $state<string | null>(null);
  passed = $state<string[]>([]);
  tab = $state<string | null>(null);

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
    navigate(first.address);
  }

  /** The tab shown is now `active`: the walk ends, where the window is, when its tab closed or another is shown
   * (Hakan, CR-651) */
  follow(active: string) {
    if (this.from === null || active === this.tab) return;
    this.#end();
  }

  #end() {
    this.from = null;
    this.passed = [];
    this.tab = null;
  }

  /** The stop shown passed (done or skipped): on to the next, or back where the walk started after the last */
  pass() {
    const stop = this.stop;
    if (!stop) return this.leave();
    this.passed = [...this.passed, stop.address];
    const next = this.stop;
    if (next) navigate(next.address);
    else this.leave();
  }

  leave() {
    const from = this.from;
    this.#end();
    if (from !== null) navigate(from);
  }
}

export const queueWalk = new QueueWalk();
