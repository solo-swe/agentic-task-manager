import type { TaskGraph } from '$generated/api';
import { loadTaskGraph } from './task-graph';

export class GraphSource {
  /** atm's graph of the project asked last; null before it answers */
  current = $state.raw<TaskGraph | null>(null);
  #project: string | null = null;
  #at: number | null = null;
  #asked = 0;
  readonly #load: typeof loadTaskGraph;

  constructor(load: typeof loadTaskGraph = loadTaskGraph) {
    this.#load = load;
  }

  /** Ask for `project`'s graph as of the page's load at `at` (the dashboard's `loadedAt`), unless it holds that one
   * already: the Graph tab's page brought it (ATM-1352); nothing for none */
  async want(project: string | null, at: number): Promise<void> {
    if (project === this.#project && at === this.#at && this.current !== null) return;
    this.#at = at;
    await this.show(project);
  }

  /** `project`'s graph as of the page's load at `at`, as the Graph tab's page answered it */
  seed(project: string, at: number, graph: TaskGraph) {
    this.#asked++;
    this.#project = project;
    this.#at = at;
    this.current = graph;
  }

  /** Ask for `project`'s graph; nothing for none */
  async show(project: string | null): Promise<void> {
    const asked = ++this.#asked;
    if (project !== this.#project) this.current = null;
    this.#project = project;
    if (!project) return;
    try {
      const graph = await this.#load(project);
      if (asked === this.#asked) this.current = graph;
    } catch (e) {
      if (asked !== this.#asked) return;
      this.#at = null;
      console.error('Loading the graph failed:', e);
    }
  }
}

/** The project's graph, the Graph tab's */
export const graphSource = new GraphSource();
