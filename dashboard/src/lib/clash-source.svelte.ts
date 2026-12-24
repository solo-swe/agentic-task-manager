// Where the cards and the details read the clashes (ATM-1233): atm's clashes of the project shown, asked again with each
// change atm tells of, the last answer kept meanwhile; another project's never shown for this one. One for the page.
import type { FieldClash } from '$generated/api';
import { loadClashes } from './clashes';

export class ClashSource {
  /** atm's clashes of the project asked last; none before it answers */
  current = $state.raw<FieldClash[]>([]);
  #project: string | null = null;
  #asked = 0;
  readonly #load: typeof loadClashes;

  constructor(load: typeof loadClashes = loadClashes) {
    this.#load = load;
  }

  /** Ask for `project`'s clashes; none for no project */
  async show(project: string | null): Promise<void> {
    const asked = ++this.#asked;
    if (project !== this.#project) this.current = [];
    this.#project = project;
    if (!project) return;
    try {
      const answer = await this.#load(project);
      if (asked === this.#asked) this.current = answer.clashes;
    } catch (e) {
      if (asked === this.#asked) console.error('Loading the clashes failed:', e);
    }
  }

  /** The clashes a settlement answered with, for the project asked last; an ask still out is dropped */
  replace(clashes: FieldClash[]): void {
    ++this.#asked;
    this.current = clashes;
  }
}

/** The page's: the project's views drive it */
export const clashSource = new ClashSource();
