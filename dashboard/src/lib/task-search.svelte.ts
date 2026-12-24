// The page's search over a project's tasks (ATM-1214): answered by atm, as `atm task list --search` is (sidedb's
// full-text index on a project on sidedb, the same syntax matched in memory on files), the tasks it finds kept from
// what the page loaded. A key or ID typed whole finds its task here, as the index searches names, descriptions, labels
// and notes' texts, never keys.
import type { Collection } from './collections';
import { findTasks, type SearchFound } from './load';
import type { Task } from './types';

/** What a search is asked of: a project's collection, the archive too once it is loaded */
export interface SearchScope {
  project: string;
  collection: Collection;
  archive: boolean;
}

export type FindFn = typeof findTasks;

/** A search as one key: its scope and its text */
const keyOf = (scope: SearchScope, text: string) =>
  JSON.stringify([scope.project, scope.collection, scope.archive, text]);

export class TaskSearch {
  readonly #find: FindFn;
  /** atm's answer to the last search asked (none for a blank text) */
  #found = $state<SearchFound | null>(null);
  /** The search asked for last: an answer to an earlier one is dropped */
  #asked = '';

  constructor(find: FindFn = findTasks) {
    this.#find = find;
  }

  /** atm's words for the text, when it isn't a search */
  readonly refused = $derived(this.#found && 'refused' in this.#found ? this.#found.refused : null);

  /** Ask atm for what `text` finds in `scope`, its working tasks and, with `scope.archive`, its archive's. A blank
   * text asks nothing. A failure keeps what was shown, and says so in the log */
  async ask(scope: SearchScope, text: string): Promise<void> {
    const words = text.trim();
    const key = keyOf(scope, words);
    this.#asked = key;
    if (!words) {
      this.#found = null;
      return;
    }
    try {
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

/** One answer of the working tasks' and the archive's: refused if either is (they take the same text) */
function joined(working: SearchFound, archived: SearchFound | null): SearchFound {
  if ('refused' in working) return working;
  if (!archived) return working;
  if ('refused' in archived) return archived;
  return { ids: new Set([...working.ids, ...archived.ids]) };
}
