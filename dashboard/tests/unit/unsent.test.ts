import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Autosaver, BoxPlace } from '../../src/lib/reviews/autosave';
import {
  autosaveUnsent,
  forgetAllUnsent,
  forgetUnsent,
  keepsUnsent,
  leaveUnsent,
  openUnsent,
  resumeUnsent,
  unsent,
  unsentKeys,
} from '../../src/lib/reviews/unsent';

// What is being written and not sent, kept outside its box (lib/reviews/unsent.ts, ATM-732)

/** The page, faked: which element has the focus */
const page = { activeElement: null as FakeBox | null };

/** A textarea, faked: its text and cursor, whether it is on the page, the focus, and its listeners. Typing puts the
 * cursor at the end, as the browser does; focusing another element blurs this one; removed with the focus, it is
 * blurred too (browsers that do) */
class FakeBox {
  selectionStart: number;
  selectionEnd: number;
  isConnected = true;
  readonly #listeners = new Map<string, Set<() => void>>();
  constructor(public value = '') {
    this.selectionStart = this.selectionEnd = value.length;
  }
  addEventListener(name: string, listener: () => void) {
    if (!this.#listeners.has(name)) this.#listeners.set(name, new Set());
    this.#listeners.get(name)!.add(listener);
  }
  removeEventListener(name: string, listener: () => void) {
    this.#listeners.get(name)?.delete(listener);
  }
  fire(name: string) {
    for (const listener of this.#listeners.get(name) ?? []) listener();
  }
  focus() {
    const was = page.activeElement;
    if (was === this) return;
    page.activeElement = this;
    was?.fire('blur');
    this.fire('focus');
  }
  setSelectionRange(start: number, end: number) {
    this.selectionStart = start;
    this.selectionEnd = end;
  }
  /** What a reader typing leaves: the text, the cursor at its end, an input event */
  type(text: string) {
    this.value = text;
    this.selectionStart = this.selectionEnd = text.length;
    this.fire('input');
  }
  remove() {
    this.isConnected = false;
    if (page.activeElement === this) {
      page.activeElement = null;
      this.fire('blur');
    }
  }
}

const box = (value = '') => new FakeBox(value);
const attach = (attachment: (el: HTMLTextAreaElement) => () => void, el: FakeBox) =>
  attachment(el as unknown as HTMLTextAreaElement);
const settle = () => new Promise((r) => queueMicrotask(() => r(null)));

beforeEach(() => {
  page.activeElement = null;
  vi.stubGlobal('document', page);
});

afterEach(() => {
  forgetAllUnsent();
  vi.unstubAllGlobals();
});

describe('keepsUnsent', () => {
  it('keeps the text, the cursor and the focus as they change', () => {
    const el = box();
    attach(keepsUnsent('reply:c1'), el);
    el.focus();
    el.type('Half');
    el.setSelectionRange(2, 3);
    el.fire('select');
    expect(unsent('reply:c1')).toEqual({ text: 'Half', start: 2, end: 3, focused: true, picked: null });
    // The cursor moved by a key or the pointer is kept too
    for (const [event, at] of [
      ['keyup', 1],
      ['pointerup', 4],
    ] as const) {
      el.setSelectionRange(at, at);
      el.fire(event);
      expect(unsent('reply:c1')).toMatchObject({ start: at, end: at });
    }
  });

  it('nothing is kept for an empty box; emptied, what was kept goes', () => {
    const el = box();
    attach(keepsUnsent('reply:c1'), el);
    el.focus();
    expect(unsent('reply:c1')).toBeUndefined();
    el.type('x');
    expect(unsent('reply:c1')).toBeDefined();
    el.type('');
    expect(unsent('reply:c1')).toBeUndefined();
  });

  it('a box made again with what was kept gets its cursor and, only if it had it, the focus; not focused anew', () => {
    const focus = vi.fn();
    const first = box();
    attach(keepsUnsent('reply:c1'), first);
    first.focus();
    first.type('Half a reply');
    first.setSelectionRange(4, 4);
    first.fire('select');
    // Removed while it had the focus: kept as focused
    first.remove();
    const again = box('Half a reply');
    attach(keepsUnsent('reply:c1', focus), again);
    expect(page.activeElement).toBe(again);
    expect([again.selectionStart, again.selectionEnd]).toEqual([4, 4]);
    expect(focus).not.toHaveBeenCalled();
  });

  it('a blur while the box stays on the page counts: made again, it doesn’t take the focus', async () => {
    const el = box();
    attach(keepsUnsent('comment:a.rs'), el);
    el.focus();
    el.type('Later');
    const other = box();
    other.focus();
    await settle();
    expect(unsent('comment:a.rs')?.focused).toBe(false);
    el.remove();
    const again = box('Later');
    attach(keepsUnsent('comment:a.rs'), again);
    expect(page.activeElement).toBe(other);
    expect([again.selectionStart, again.selectionEnd]).toEqual([5, 5]);
  });

  it('a box off the page keeps nothing more, and a blur with nothing kept is harmless', async () => {
    const el = box();
    attach(keepsUnsent('reply:c1'), el);
    el.focus();
    el.remove();
    el.type('gone');
    await settle();
    expect(unsent('reply:c1')).toBeUndefined();
  });

  it('a box just opened (nothing kept, or another text) is focused by the focus given, its cleanup called', () => {
    const undo = vi.fn();
    const focus = vi.fn(() => undo);
    const detach = attach(keepsUnsent('reply:c1', focus), box());
    expect(focus).toHaveBeenCalledTimes(1);
    detach();
    expect(undo).toHaveBeenCalled();
    // Something kept for another text: a box opened anew, not the one remade
    const el = box();
    attach(keepsUnsent('reply:c2'), el);
    el.type('kept');
    attach(keepsUnsent('reply:c2', focus), box('other'));
    expect(focus).toHaveBeenCalledTimes(2);
  });

  it('detached, it no longer keeps anything, nor hears a blur', async () => {
    const el = box();
    const detach = attach(keepsUnsent('reply:c1'), el);
    el.focus();
    el.type('before');
    detach();
    el.type('after');
    box().focus();
    await settle();
    expect(unsent('reply:c1')).toMatchObject({ text: 'before', focused: true });
  });
});

describe('kept as drafts as it is typed (ATM-883)', () => {
  /** A saver that records what the boxes told it */
  function fakeSaver() {
    const told: string[] = [];
    const saver = {
      changed: (key: string, place: BoxPlace, text: string) => told.push(`changed ${key} ${place.kind} ${text}`),
      drop: (key: string) => told.push(`drop ${key}`),
      resume: (key: string, id: string) => told.push(`resume ${key} ${id}`),
      flush: async () => void told.push('flush'),
    } as unknown as Autosaver;
    return { saver, told };
  }
  const onLines: BoxPlace = { kind: 'comment', path: 'a.rs', picked: { side: 'new', lines: [2, 2], quote: 'x' } };

  it('a box that says where its comment goes tells the saver as it is typed, and keeps its lines', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    const el = box();
    attach(
      keepsUnsent('comment:a.rs', undefined, () => onLines),
      el,
    );
    el.type('Rename');
    expect(told).toEqual(['changed comment:a.rs comment Rename']);
    expect(unsent('comment:a.rs')?.picked).toEqual(onLines.kind === 'comment' ? onLines.picked : null);
    // Emptied: told, with no text (the saver drops it)
    el.type('');
    expect(told.at(-1)).toBe('changed comment:a.rs comment ');
  });

  it('a box saying nowhere (none, or null: nothing picked yet) tells the saver nothing', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    for (const [key, place] of [
      ['reply:c1', undefined],
      ['comment:b.rs', () => null],
    ] as const) {
      const el = box();
      attach(keepsUnsent(key, undefined, place), el);
      el.type('x');
    }
    expect(told).toEqual([]);
  });

  it('a reply’s box is saved as a reply, with no lines', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    const el = box();
    attach(
      keepsUnsent('reply:c2', undefined, () => ({ kind: 'reply', to: 'c2' })),
      el,
    );
    el.type('Agreed');
    expect(told).toEqual(['changed reply:c2 reply Agreed']);
    expect(unsent('reply:c2')?.picked).toBeNull();
  });

  it('forgetting a box drops its draft; without a saver, it is kept in the page only', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    forgetUnsent('reply:c1');
    expect(told).toEqual(['drop reply:c1']);
    autosaveUnsent(null);
    const el = box();
    attach(
      keepsUnsent('reply:c2', undefined, () => ({ kind: 'reply', to: 'c2' })),
      el,
    );
    el.type('Only here');
    expect(told).toEqual(['drop reply:c1']);
    expect(unsent('reply:c2')?.text).toBe('Only here');
  });

  it('an unfinished draft found on opening seeds its box (its text, cursor at the end, lines), unless the page kept newer', () => {
    const { saver, told } = fakeSaver();
    autosaveUnsent(saver);
    resumeUnsent('comment:a.rs', 'd2', onLines, 'Half a thought');
    expect(unsent('comment:a.rs')).toEqual({
      text: 'Half a thought',
      start: 14,
      end: 14,
      focused: false,
      picked: { side: 'new', lines: [2, 2], quote: 'x' },
    });
    // What the page still holds (typed since that draft was saved) wins; the saver goes on with the draft
    const el = box();
    attach(keepsUnsent('reply:c1'), el);
    el.type('Newer text');
    resumeUnsent('reply:c1', 'd3', { kind: 'reply', to: 'c1' }, 'Older');
    expect(unsent('reply:c1')?.text).toBe('Newer text');
    expect(told).toEqual(['resume comment:a.rs d2', 'resume reply:c1 d3']);
    // A reply's draft has no lines; without a saver it is seeded all the same
    autosaveUnsent(null);
    resumeUnsent('reply:c9', 'd4', { kind: 'reply', to: 'c9' }, 'Hm');
    expect(unsent('reply:c9')).toMatchObject({ text: 'Hm', picked: null });
  });

  it('the same review’s page again keeps what was typed on it; another review’s starts with none', () => {
    openUnsent('r1');
    const el = box();
    attach(keepsUnsent('reply:c1'), el);
    el.type('Mine');
    openUnsent('r1');
    expect(unsent('reply:c1')?.text).toBe('Mine');
    openUnsent('r2');
    expect(unsent('reply:c1')).toBeUndefined();
  });

  it('the page leaving saves what waits with its own saver, and lets go of it; never the next page’s', () => {
    const mine = fakeSaver();
    const next = fakeSaver();
    autosaveUnsent(mine.saver);
    leaveUnsent(mine.saver);
    expect(mine.told).toEqual(['flush']);
    forgetUnsent('reply:c1');
    expect(mine.told).toEqual(['flush']);
    // The next page's saver set before the last one's leave: it stays
    autosaveUnsent(next.saver);
    leaveUnsent(mine.saver);
    forgetUnsent('reply:c1');
    expect(next.told).toEqual(['drop reply:c1']);
    leaveUnsent(null);
    expect(next.told).toEqual(['drop reply:c1']);
  });
});

describe('forgetting', () => {
  it('one key, or all of them (the review’s page gone)', () => {
    for (const key of ['reply:c1', 'comment:a.rs']) {
      const el = box();
      attach(keepsUnsent(key), el);
      el.type(key);
    }
    expect(unsentKeys().sort()).toEqual(['comment:a.rs', 'reply:c1']);
    forgetUnsent('reply:c1');
    expect(unsentKeys()).toEqual(['comment:a.rs']);
    forgetAllUnsent();
    expect(unsentKeys()).toEqual([]);
  });
});
