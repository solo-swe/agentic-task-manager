// Where the dependency graph reads its nodes (ATM-1224): atm's graph of the project, asked again with each change while
// the graph is shown, the last answer kept meanwhile so the graph doesn't blank; another project's never shown for
// this one.
import type { TaskGraph } from '$generated/api';
import { loadTaskGraph } from './task-graph';

export class GraphSource {
  /** atm's graph of the project asked last; null before it answers */
  current = $state.raw<TaskGraph | null>(null);
  #project: string | null = null;
  #asked = 0;
  readonly #load: typeof loadTaskGraph;

  constructor(load: typeof loadTaskGraph = loadTaskGraph) {
    this.#load = load;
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
      if (asked === this.#asked) console.error('Loading the graph failed:', e);
    }
  }
}
