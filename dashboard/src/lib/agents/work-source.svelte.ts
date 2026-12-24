// Where the Agents tab reads its work (ATM-1231): atm's agent work of the project, asked again with each change while
// the tab is shown, the last answer kept meanwhile so the timeline doesn't blank; another project's never shown for
// this one.
import type { AgentWork } from '$generated/api';
import { loadAgentWork } from './agent-work';

export class WorkSource {
  /** atm's agent work of the project asked last; null before it answers */
  current = $state.raw<AgentWork | null>(null);
  #project: string | null = null;
  #asked = 0;
  readonly #load: typeof loadAgentWork;

  constructor(load: typeof loadAgentWork = loadAgentWork) {
    this.#load = load;
  }

  /** Ask for `project`'s work; nothing for none */
  async show(project: string | null): Promise<void> {
    const asked = ++this.#asked;
    if (project !== this.#project) this.current = null;
    this.#project = project;
    if (!project) return;
    try {
      const work = await this.#load(project);
      if (asked === this.#asked) this.current = work;
    } catch (e) {
      if (asked === this.#asked) console.error('Loading the agent work failed:', e);
    }
  }
}
