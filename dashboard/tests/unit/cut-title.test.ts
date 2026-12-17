import { afterEach, describe, expect, it, vi } from 'vitest';
import { cutTitle, fullTextWhenCut } from '../../src/lib/ui/cut-title';

// A one-line bar's part cut short with … shows its whole text on hover (ATM-1093)
describe('cutTitle', () => {
  it.each([
    [200, 120, 'A long notice', 'A long notice'],
    [120, 120, 'Fits', null],
    [80, 120, 'Narrower', null],
    [200, 120, '', null],
  ])('%i wide in a box of %i, %j → %j', (scrollWidth, clientWidth, text, title) => {
    expect(cutTitle({ scrollWidth, clientWidth }, text)).toBe(title);
  });
});

describe('fullTextWhenCut', () => {
  /** The observers it starts, to be told a change by hand */
  const observers: { callback: () => void; disconnected: boolean }[] = [];
  class FakeObserver {
    entry: { callback: () => void; disconnected: boolean };
    constructor(callback: () => void) {
      this.entry = { callback, disconnected: false };
      observers.push(this.entry);
    }
    observe() {}
    disconnect() {
      this.entry.disconnected = true;
    }
  }
  vi.stubGlobal('ResizeObserver', FakeObserver);
  vi.stubGlobal('MutationObserver', FakeObserver);
  afterEach(() => (observers.length = 0));

  /** An element as the bar lays it out: its text, how wide that is, how wide its box */
  const part = (text: string, scrollWidth: number, clientWidth: number) => {
    const attributes = new Map<string, string>();
    return {
      textContent: ` ${text} `,
      scrollWidth,
      clientWidth,
      get title() {
        return attributes.get('title') ?? '';
      },
      set title(value: string) {
        attributes.set('title', value);
      },
      removeAttribute: (name: string) => attributes.delete(name),
      hasTitle: () => attributes.has('title'),
    };
  };

  it('titles a part cut short at once, and drops the title once it fits, as its box or text changes', () => {
    const el = part('Atm refused the move', 300, 100);
    const detach = fullTextWhenCut(el as unknown as HTMLElement);
    expect(el.title).toBe('Atm refused the move');
    // The window widened: it fits, no title
    el.clientWidth = 400;
    observers[0].callback();
    expect(el.hasTitle()).toBe(false);
    // Its text changed and is cut again
    el.textContent = 'Another, much longer notice';
    el.scrollWidth = 500;
    observers[1].callback();
    expect(el.title).toBe('Another, much longer notice');
    detach();
    expect(observers.every((o) => o.disconnected)).toBe(true);
  });

  it('a part that fits from the start has no title', () => {
    const el = part('v0.51.0', 40, 60);
    fullTextWhenCut(el as unknown as HTMLElement);
    expect(el.hasTitle()).toBe(false);
  });
});
