import { SvelteMap } from 'svelte/reactivity';
import { loadTaskDetail } from './task-detail';
import { statusLabel, taskKind, type StatusKind, type Vocabulary } from './vocab';

/** What a card shows of a task: its name, its status's kind (atm's) and its label */
export interface TaskCardFacts {
  name: string;
  kind: StatusKind | undefined;
  label: string;
}

export class TaskCards {
  #facts = new SvelteMap<string, TaskCardFacts | null>();
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- read only here, never drawn
  #asked = new Map<string, unknown>();
  readonly #load: typeof loadTaskDetail;

  constructor(load: typeof loadTaskDetail = loadTaskDetail) {
    this.#load = load;
  }

  /** Task `ref` of `project` as a card shows it, labeled by `vocab`; null until atm answers, and for no such task.
   * Asked when first wanted and again when `stamp` (the page's data) moves */
  of(project: string, ref: string, vocab: Vocabulary, stamp: unknown): TaskCardFacts | null {
    const key = `${project}\n${ref}`;
    if (!this.#asked.has(key) || this.#asked.get(key) !== stamp) {
      this.#asked.set(key, stamp);
      queueMicrotask(() => void this.#ask(key, project, ref, vocab, stamp));
    }
    return this.#facts.get(key) ?? null;
  }

  async #ask(key: string, project: string, ref: string, vocab: Vocabulary, stamp: unknown) {
    try {
      const shown = await this.#load(project, ref);
      const task = shown?.task;
      const facts = task ? { name: task.name, kind: taskKind(task), label: statusLabel(vocab, task.status) } : null;
      if (this.#asked.get(key) === stamp) this.#facts.set(key, facts);
    } catch (e) {
      console.error('Loading a tab’s task failed:', e);
    }
  }
}

/** The sidebar's cards' tasks */
export const taskCards = new TaskCards();
