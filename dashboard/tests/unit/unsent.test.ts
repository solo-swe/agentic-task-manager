import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  forgetAllUnsent,
  forgetUnsent,
  keepsUnsent,
  openUnsent,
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
    expect(unsent('reply:c1')).toEqual({ text: 'Half', start: 2, end: 3, focused: true });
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

describe('one review at a time', () => {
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
