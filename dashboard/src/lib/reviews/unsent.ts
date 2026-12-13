// What is being written and not sent yet, kept outside the box it is written in (ATM-732): a comment or reply box in
// the diff view sits in a run of rows that an update of the review may cut again (a chain arriving above it), which
// makes the box again. Its text, its cursor and whether it had the focus are kept here as they change, by what the box
// is for (`comment:<file>`, `reply:<comment id>`, `review-comment`), so the box made again comes back as it was. One
// review at a time: another review's page opening forgets them all (`openUnsent`).
//
// And kept beyond the page (ATM-883): where the page keeps drafts, a box that says where its comment goes (`place`)
// is saved as an unfinished draft as it is typed (`autosave.ts`), and the page opens it again from there
// (`resumeUnsent`). A box sent, added to the review, canceled or emptied (`forgetUnsent`) drops its unfinished draft.

import type { Autosaver, BoxPlace } from './autosave';
import type { LineSelection } from './types';

export interface UnsentDraft {
  text: string;
  start: number;
  end: number;
  focused: boolean;
  /** The lines a file's comment is on, to open its box there again */
  picked?: LineSelection | null;
}

const kept = new Map<string, UnsentDraft>();
/** The review's page's saver, while it has one */
let saver: Autosaver | null = null;

/** What is kept for `key`, if anything */
export function unsent(key: string): UnsentDraft | undefined {
  return kept.get(key);
}

/** The box for `key` was sent or closed: nothing kept for it, and its unfinished draft gone */
export function forgetUnsent(key: string) {
  kept.delete(key);
  saver?.drop(key);
}

/** Every key kept, for a component to find its own among (a chain's replies) */
export function unsentKeys(): string[] {
  return [...kept.keys()];
}

/** The review's page saves what is typed with `autosaver` (ATM-883); none: kept in the page only */
export function autosaveUnsent(autosaver: Autosaver | null) {
  saver = autosaver;
}

/** An unfinished draft (`id`) found as the page opens: its box opens again with its text, and goes on keeping it */
export function resumeUnsent(key: string, id: string, place: BoxPlace, text: string) {
  if (!kept.has(key))
    kept.set(key, {
      text,
      start: text.length,
      end: text.length,
      focused: false,
      picked: place.kind === 'comment' ? place.picked : null,
    });
  saver?.resume(key, id, place, text);
}

/** The review whose page the boxes kept are of */
let keptOf: string | null = null;

/** Review `id`'s page opens: what was kept for another review's goes (ATM-675: nothing typed on one review stays for
 * the next); its own stays (ATM-883: its page shown again, in a tab switched back to, before its last save is in) */
export function openUnsent(id: string) {
  if (keptOf !== id) kept.clear();
  keptOf = id;
}

/** The review's page went: what waits to be saved is saved now, by its own saver (`owner`), never the next page's */
export function leaveUnsent(owner: Autosaver | null) {
  if (!owner) return;
  void owner.flush();
  if (saver === owner) saver = null;
}

/** Nothing kept, for any review */
export function forgetAllUnsent() {
  kept.clear();
  keptOf = null;
  saver = null;
}

/**
 * An attachment for a box written in (`{@attach keepsUnsent('reply:c9', focusOnShow)}`): what it holds, its cursor
 * and its focus kept as they change. A box made again, with something kept for it, gets its cursor back, and the
 * focus only if it had it (so a box remade under a reader writing elsewhere doesn't take it from them); a box just
 * opened is focused by `focus` (its text is the component's, bound to the box, and comes back through `unsent`). A
 * box removed while it had the focus keeps that: a blur only counts once the box is still on the page after it.
 * `place`: where its comment goes, for the page to save it as it is typed (ATM-883); none, or null, kept here only.
 */
export function keepsUnsent(
  key: string,
  focus?: (el: HTMLElement) => void | (() => void),
  place?: () => BoxPlace | null,
) {
  return (el: HTMLTextAreaElement) => {
    const was = kept.get(key);
    let unfocus: void | (() => void);
    if (was && el.value === was.text) {
      if (was.focused) el.focus({ preventScroll: true });
      el.setSelectionRange(was.start, was.end);
    } else unfocus = focus?.(el);
    const save = () => {
      if (!el.isConnected) return;
      const where = place?.() ?? null;
      if (where) saver?.changed(key, where, el.value);
      if (!el.value) {
        kept.delete(key);
        return;
      }
      kept.set(key, {
        text: el.value,
        start: el.selectionStart,
        end: el.selectionEnd,
        focused: document.activeElement === el,
        picked: where?.kind === 'comment' ? where.picked : null,
      });
    };
    const blur = () =>
      queueMicrotask(() => {
        const now = kept.get(key);
        if (el.isConnected && now) now.focused = false;
      });
    const events = ['input', 'select', 'keyup', 'pointerup', 'focus'] as const;
    for (const name of events) el.addEventListener(name, save);
    el.addEventListener('blur', blur);
    return () => {
      unfocus?.();
      for (const name of events) el.removeEventListener(name, save);
      el.removeEventListener('blur', blur);
    };
  };
}
