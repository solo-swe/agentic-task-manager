import type { TaskHistory } from '$generated/api';
import type { DataVersion } from '../tasks/list-source.svelte';
import { loadTaskHistory } from './task-history';

export class HistorySource {
  /** atm's history of the project asked last; null before it answers */
  current = $state.raw<TaskHistory | null>(null);
  #project: string | null = null;
  #version: DataVersion | null = null;
  #asked = 0;
  readonly #load: typeof loadTaskHistory;

  constructor(load: typeof loadTaskHistory = loadTaskHistory) {
    this.#load = load;
  }

  /** Ask for `project`'s history of its data `version` (the dashboard's `dataVersion`), unless it was asked of it
   * already (ATM-1238: the Activity pill and the Progress tab read the same, and a load that changed nothing asks
   * nothing); nothing for none */
  async want(project: string | null, version: DataVersion): Promise<void> {
    if (project === this.#project && version === this.#version) return;
    this.#version = version;
    await this.show(project);
  }

  /** `project`'s history of its data `version`, as the Progress tab's page answered it (ATM-1352) */
  seed(project: string, version: DataVersion, history: TaskHistory) {
    this.#asked++;
    this.#project = project;
    this.#version = version;
    this.current = history;
  }

  /** Ask for `project`'s history; nothing for none */
  async show(project: string | null): Promise<void> {
    const asked = ++this.#asked;
    if (project !== this.#project) this.current = null;
    this.#project = project;
    if (!project) return;
    try {
      const history = await this.#load(project);
      if (asked === this.#asked) this.current = history;
    } catch (e) {
      if (asked !== this.#asked) return;
      this.#version = null;
      console.error('Loading the history failed:', e);
    }
  }
}

/** The shown project's history, the Activity pill's and the Progress tab's */
export const projectHistory = new HistorySource();
