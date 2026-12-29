import type { Collection } from './collections';
import { findTasks, type SearchFound } from './load';
import type { Task } from './types';

/** What a search is asked of: a project's collection, the archive too where one is kept */
export interface SearchScope {
  project: string;
  collection: Collection;
  archive: boolean;
}

export type FindFn = typeof findTasks;

const keyOf = (scope: SearchScope, text: string) =>
  JSON.stringify([scope.project, scope.collection, scope.archive, text]);

export class TaskSearch {
  readonly #find: FindFn;
  #found = $state<SearchFound | null>(null);
  #asked = '';

  constructor(find: FindFn = findTasks) {
    this.#find = find;
  }

  /** atm's words for the text, when it isn't a search */
  readonly refused = $derived(this.#found && 'refused' in this.#found ? this.#found.refused : null);

  /** Ask atm for what `text` finds in `scope`, its working tasks and, with `scope.archive`, its archive's. With
   * `matched` false (a tab whose pages atm searches itself, ATM-1359), only whether atm takes the text: no task is
   * sent, and every task matches until a tab that matches here asks. A blank text asks nothing. A failure keeps what
   * was shown, and says so in the log */
  async ask(scope: SearchScope, text: string, matched = true): Promise<void> {
    const words = text.trim();
    const key = keyOf(scope, words) + (matched ? '' : ':checked');
    this.#asked = key;
    if (!words) {
      this.#found = null;
      return;
    }
    try {
      if (!matched) {
        const checked = await this.#find(scope.project, words, { collection: scope.collection, limit: 0 });
        if (this.#asked === key) this.#found = 'refused' in checked ? checked : null;
        return;
      }
      const options = { collection: scope.collection };
      const [working, archived] = await Promise.all([
        this.#find(scope.project, words, options),
        scope.archive ? this.#find(scope.project, words, { ...options, archived: true }) : null,
      ]);
      if (this.#asked !== key) return;
      this.#found = joined(working, archived);
    } catch (e) {
      console.error('The search failed:', e);
    }
  }

  /**
   * The tasks of `tasks` that `text` keeps: all for a blank text; the task whose key or ID it is, typed whole; else
   * those atm found for it, or, until its answer comes, those it found for the last search (all, before any). A text
   * that isn't a search keeps none.
   */
  matches(tasks: Task[], text: string): Task[] {
    const words = text.trim();
    if (!words) return tasks;
    const byName = this.named(tasks, words);
    if (byName.length) return byName;
    const found = this.#found;
    if (!found) return tasks;
    if ('refused' in found) return [];
    return tasks.filter((t) => found.ids.has(t.id));
  }

  /** The tasks of `tasks` whose key or ID `text` is, typed whole (ATM-1235: the List asks atm for them by their IDs);
   * none for a blank text */
  named(tasks: readonly Task[], text: string): Task[] {
    const named = text.trim().toLowerCase();
    if (!named) return [];
    return tasks.filter((t) => t.id.toLowerCase() === named || t.key?.toLowerCase() === named);
  }
}

function joined(working: SearchFound, archived: SearchFound | null): SearchFound {
  if ('refused' in working) return working;
  if (!archived) return working;
  if ('refused' in archived) return archived;
  return { ids: new Set([...working.ids, ...archived.ids]) };
}
