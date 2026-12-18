import type { ClaimMap } from './claims';
import type { LoadedTasks, Validators } from './load';
import type { Worktree } from './worktrees';

/** A project as last loaded, kept to show it again at once (T-525) */
export interface KeptProject {
  loaded: LoadedTasks;
  validators: Validators | undefined;
  claims: ClaimMap;
  worktrees: Worktree[];
  worktreesValidators: Validators | undefined;
}

/** How many projects are kept */
export const KEPT_PROJECTS = 8;

/** The last few projects shown, by key (a workspace's and the project's id, ATM-675), out of the dashboard's state
 * (ATM-745): a switch back to one shows it at once, and the load that follows brings what changed. The least recently
 * kept goes first; each kept project's own name stays, for the app's tabs. */
export class ProjectCache {
  /** The kept projects' own names (their tasks.json's), by key: the app's tabs name a project as its page does */
  names = $state.raw<Record<string, string>>({});
  // Nothing drawn reads it: a plain map, in the order kept
  // eslint-disable-next-line svelte/prefer-svelte-reactivity
  #kept = new Map<string, KeptProject>();
  readonly #size: number;

  constructor(size = KEPT_PROJECTS) {
    this.#size = size;
  }

  get(key: string): KeptProject | undefined {
    return this.#kept.get(key);
  }

  has(key: string): boolean {
    return this.#kept.has(key);
  }

  /** Keep `project` under `key`, named `name`, as the latest: the oldest goes past the size */
  keep(key: string, name: string, project: KeptProject) {
    if (this.names[key] !== name) this.names = { ...this.names, [key]: name };
    this.#kept.delete(key);
    this.#kept.set(key, project);
    if (this.#kept.size > this.#size) this.#kept.delete(this.#kept.keys().next().value!);
  }
}
