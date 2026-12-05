import type { LineSelection } from './types';

// What a comment or reply box holds, kept as it is typed (ATM-883): saved after a pause as one of the user's drafts,
// marked unfinished (never sent with a decision, counted or shown as a draft), and updated as the text changes, so
// leaving the page (another tab, a reload) never loses it: the page opens the box again with it. The box sent (Comment
// now), added to the review as a draft, canceled or emptied, its unfinished draft goes. One saver per review's page;
// each box by what it is for (`unsent.ts`'s keys: `comment:<file>`, `reply:<comment id>`, `review-comment`).

/** Where a box's comment goes: on lines of a file (`picked`), a whole file or the review (`path` null), or a reply */
export type BoxPlace =
  { kind: 'comment'; path: string | null; picked: LineSelection | null } | { kind: 'reply'; to: string };

/** How the page keeps unfinished drafts: each answers quietly (no reload, nothing busy) */
export interface AutosaveStore {
  /** A new unfinished draft: its ID, or null when it wasn't kept */
  add(place: BoxPlace, body: string): Promise<string | null>;
  /** Its text now; false when it wasn't kept */
  update(id: string, body: string): Promise<boolean>;
  remove(id: string): Promise<void>;
}

/** The pause after the last keystroke before what was typed is saved */
export const AUTOSAVE_MS = 800;

interface Box {
  place: BoxPlace;
  /** The text to keep, and the text kept (what the draft holds) */
  text: string;
  saved: string;
  /** The unfinished draft holding it, once there is one */
  id: string | null;
  timer: ReturnType<typeof setTimeout> | null;
  /** Its saves, one after another: an update never overtakes the add that gives its ID */
  queue: Promise<void>;
}

export class Autosaver {
  readonly #store: AutosaveStore;
  readonly #delay: number;
  readonly #boxes = new Map<string, Box>();

  constructor(store: AutosaveStore, delay = AUTOSAVE_MS) {
    this.#store = store;
    this.#delay = delay;
  }

  /** An unfinished draft found as the page opens (`id`, holding `text`): box `key` goes on keeping it */
  resume(key: string, id: string, place: BoxPlace, text: string): void {
    this.#boxes.set(key, { place, text, saved: text, id, timer: null, queue: Promise.resolve() });
  }

  /** The draft box `key` is kept in, if any */
  draftOf(key: string): string | null {
    return this.#boxes.get(key)?.id ?? null;
  }

  /** Box `key` holds `text` now, for `place`: saved once typing pauses; emptied, its draft goes */
  changed(key: string, place: BoxPlace, text: string): void {
    if (!text.trim()) return this.drop(key);
    let box = this.#boxes.get(key);
    if (!box) {
      box = { place, text: '', saved: '', id: null, timer: null, queue: Promise.resolve() };
      this.#boxes.set(key, box);
    }
    box.place = place;
    if (text === box.text) return;
    box.text = text;
    if (box.timer) clearTimeout(box.timer);
    const it = box;
    box.timer = setTimeout(() => this.#save(it), this.#delay);
  }

  /** Box `key` sent, added to the review, canceled or emptied: nothing more saved, its unfinished draft removed */
  drop(key: string): void {
    const box = this.#boxes.get(key);
    if (!box) return;
    this.#boxes.delete(key);
    if (box.timer) clearTimeout(box.timer);
    box.timer = null;
    this.#then(box, async () => {
      if (box.id) await this.#store.remove(box.id);
      box.id = null;
    });
  }

  /** The page goes: what waits for its pause is saved now; done once every save is */
  async flush(): Promise<void> {
    const boxes = [...this.#boxes.values()];
    for (const box of boxes)
      if (box.timer) {
        clearTimeout(box.timer);
        this.#save(box);
      }
    await Promise.all(boxes.map((b) => b.queue));
  }

  #save(box: Box): void {
    box.timer = null;
    this.#then(box, async () => {
      // Dropped meanwhile (sent, canceled): not added again
      if (![...this.#boxes.values()].includes(box)) return;
      const text = box.text;
      if (text === box.saved) return;
      if (box.id && (await this.#store.update(box.id, text))) {
        box.saved = text;
        return;
      }
      // None yet, or its draft is gone (sent from another tab, removed in a terminal): a new one
      box.id = await this.#store.add(box.place, text);
      if (box.id) box.saved = text;
    });
  }

  #then(box: Box, step: () => Promise<void>): void {
    box.queue = box.queue.then(step).catch(() => {
      // Not kept this time: the next pause tries again, and the box keeps its text in the page meanwhile
    });
  }
}
