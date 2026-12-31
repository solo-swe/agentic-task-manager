import type { Collection } from './collections';
import { loadTaskDetail, type DetailContent } from './task-detail';

export class DetailSource {
  /** What atm answered for the task asked last; null before it answers, or when it names no task */
  current = $state.raw<DetailContent | null>(null);
  /** atm answered that the key names no task */
  missing = $state(false);
  /** Asking atm failed, and it hasn't answered for this task since */
  failed = $state(false);
  #key: string | null = null;
  #asked = 0;
  readonly #load: typeof loadTaskDetail;

  constructor(load: typeof loadTaskDetail = loadTaskDetail) {
    this.#load = load;
  }

  /** Ask for the task `key` names in `project`'s `collection`; nothing for none */
  async show(project: string | null, key: string | null, collection: Collection): Promise<void> {
    const asked = ++this.#asked;
    const same = `${project}\n${collection}\n${key}` === this.#key;
    this.#key = `${project}\n${collection}\n${key}`;
    if (!same) {
      this.current = null;
      this.missing = false;
      this.failed = false;
    }
    if (!project || !key) return;
    try {
      const content = await this.#load(project, key, collection);
      if (asked !== this.#asked) return;
      this.current = content;
      this.missing = content === null;
      this.failed = false;
    } catch (e) {
      if (asked !== this.#asked) return;
      console.error('Loading the task failed:', e);
      this.failed = true;
    }
  }
}
