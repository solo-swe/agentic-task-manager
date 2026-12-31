import { describe, expect, it, vi } from 'vitest';
import { goesThrough, keepKeysWithPopups, openPopup, POPUP } from '../../src/lib/modal-keys';

const key = (key: string, mods: { meta?: boolean; ctrl?: boolean; alt?: boolean } = {}, target: unknown = null) => ({
  key,
  metaKey: !!mods.meta,
  ctrlKey: !!mods.ctrl,
  altKey: !!mods.alt,
  target: target as EventTarget | null,
});

describe('the keys that reach the page under a popup (ATM-1465)', () => {
  it.each([
    ['Escape', key('Escape')],
    ['⌘[ (Back)', key('[', { meta: true })],
    ['Alt and ← (Back)', key('ArrowLeft', { alt: true })],
    ['Ctrl and , (Settings)', key(',', { ctrl: true })],
    ['Ctrl and a digit (the switcher)', key('2', { ctrl: true })],
    ['Backspace (up a level)', key('Backspace')],
  ])('%s goes through', (_, e) => {
    expect(goesThrough(e)).toBe(true);
  });

  it.each([
    ['an arrow', key('ArrowDown')],
    ['Tab', key('Tab')],
    ['Enter', key('Enter')],
    ['a letter', key('n')],
    ['?', key('?')],
  ])('%s stays with the popup', (_, e) => {
    expect(goesThrough(e)).toBe(false);
  });
});

describe('the popup open over the page', () => {
  const doc = (found: string[]) =>
    ({ querySelectorAll: (selector: string) => (selector === POPUP ? found : []) }) as unknown as Document;

  it('none open: null; several: the last drawn, the topmost', () => {
    expect(openPopup(doc([]))).toBeNull();
    expect(openPopup(doc(['details', 'menu']))).toBe('menu');
  });

  it('counts a task’s details, a dialog, a popover and a menu, open only', () => {
    expect(POPUP).toContain('#detail-overlay.open');
    for (const role of ['dialog', 'alertdialog', 'menu'])
      expect(POPUP).toContain(`[role="${role}"][data-state="open"]`);
  });

  it('a field’s Backspace is typing: it stays with the popup', () => {
    expect(goesThrough(key('Backspace', {}, { tagName: 'TEXTAREA' }))).toBe(false);
    expect(goesThrough(key('Backspace', {}, { tagName: 'DIV', isContentEditable: true }))).toBe(false);
  });
});

describe('keepKeysWithPopups: one guard on the window (ATM-1465)', () => {
  const inside = { inside: true };
  const outside = { inside: false };
  function setup(open: boolean) {
    const first = { focus: vi.fn() };
    const documentListeners = new Set<(e: unknown) => void>();
    const received: { type: string; init: { key: string } }[] = [];
    const popup = {
      contains: (n: { inside?: boolean }) => !!n?.inside,
      querySelector: () => first,
      dispatchEvent: (e: { type: string; init: { key: string } }) => received.push(e),
    };
    let guard: ((e: unknown) => void) | null = null;
    const win = {
      document: {
        querySelectorAll: () => (open ? [popup] : []),
        addEventListener: (_: string, fn: (e: unknown) => void) => documentListeners.add(fn),
        removeEventListener: (_: string, fn: (e: unknown) => void) => documentListeners.delete(fn),
      },
      addEventListener: (_: string, fn: (e: unknown) => void, opts: unknown) => {
        expect(opts).toEqual({ capture: true });
        guard = fn;
      },
      removeEventListener: () => (guard = null),
      KeyboardEvent: class {
        constructor(
          public type: string,
          public init: { key: string },
        ) {}
      },
    } as unknown as Window & typeof globalThis;
    const stop = keepKeysWithPopups(win);
    const press = (keyName: string, target: unknown, mods = {}) => {
      const e = {
        ...key(keyName, mods, target),
        type: 'keydown',
        stopPropagation: vi.fn(),
        stopImmediatePropagation: vi.fn(),
        preventDefault: vi.fn(),
      };
      guard!(e);
      return { e, atDocument: () => [...documentListeners].forEach((fn) => fn(e)) };
    };
    return { press, first, stop, guardOn: () => guard !== null, documentListeners, received };
  }

  it('no popup open: every key reaches the page', () => {
    const { press } = setup(false);
    const { e } = press('ArrowDown', outside);
    expect(e.stopImmediatePropagation).not.toHaveBeenCalled();
    expect(e.stopPropagation).not.toHaveBeenCalled();
  });

  it('pressed in the popup: its own handlers get it, and it stops at the document, short of the window', () => {
    const { press, documentListeners } = setup(true);
    const { e, atDocument } = press('ArrowDown', inside);
    expect(e.stopImmediatePropagation).not.toHaveBeenCalled();
    expect(e.stopPropagation).not.toHaveBeenCalled();
    atDocument();
    expect(e.stopPropagation).toHaveBeenCalled();
    expect(documentListeners.size).toBe(0);
  });

  it('pressed in the popup twice: each stops once, the other’s listener leaving it be', () => {
    const { press } = setup(true);
    const held = press('ArrowDown', inside);
    const other = press('ArrowUp', inside);
    held.atDocument();
    expect(other.e.stopPropagation).not.toHaveBeenCalled();
    other.atDocument();
    expect(held.e.stopPropagation).toHaveBeenCalledTimes(1);
    expect(other.e.stopPropagation).toHaveBeenCalledTimes(1);
  });

  it('pressed in the popup and stopped there by its own handler: the document listens no more after it', () => {
    vi.useFakeTimers();
    const { press, documentListeners } = setup(true);
    press('ArrowDown', inside);
    expect(documentListeners.size).toBe(1);
    vi.runAllTimers();
    expect(documentListeners.size).toBe(0);
    vi.useRealTimers();
  });

  it('pressed outside it: the page never gets it, the popup does', () => {
    const { press, received } = setup(true);
    const arrow = press('ArrowDown', outside).e;
    expect(arrow.stopImmediatePropagation).toHaveBeenCalled();
    expect(arrow.preventDefault).toHaveBeenCalled();
    expect(received).toEqual([{ type: 'keydown', init: arrow }]);
  });

  it('Tab pressed outside it: focus goes into the popup, the key with it no further', () => {
    const { press, first, received } = setup(true);
    const tab = press('Tab', outside).e;
    expect(tab.stopImmediatePropagation).toHaveBeenCalled();
    expect(tab.preventDefault).toHaveBeenCalled();
    expect(first.focus).toHaveBeenCalled();
    expect(received).toEqual([]);
  });

  it('a key that goes elsewhere passes, in the popup or out of it', () => {
    const { press } = setup(true);
    for (const target of [inside, outside]) {
      const { e } = press('[', target, { meta: true });
      expect(e.stopImmediatePropagation).not.toHaveBeenCalled();
    }
    expect(press('Escape', outside).e.stopImmediatePropagation).not.toHaveBeenCalled();
  });

  it('stopped, it listens no more', () => {
    const { stop, guardOn } = setup(true);
    stop();
    expect(guardOn()).toBe(false);
  });
});
