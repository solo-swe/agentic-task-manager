// Where the details panel or a task's page reads its task (ATM-1222): from atm by its key, again with each change, the
// last answer kept meanwhile, so the details don't blank while they are asked again; another task's details are
// never shown for this one.
import type { Collection } from './collections';
import { loadTaskDetail, type DetailContent } from './task-detail';

export class DetailSource {
  /** What atm answered for the task asked last; null before it answers, or when it names no task */
  current = $state.raw<DetailContent | null>(null);
  /** atm answered that the key names no task */
  missing = $state(false);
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
    }
    if (!project || !key) return;
    try {
      const content = await this.#load(project, key, collection);
      if (asked !== this.#asked) return;
      this.current = content;
      this.missing = content === null;
    } catch (e) {
      if (asked === this.#asked) console.error('Loading the task failed:', e);
    }
  }
}
