import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { DRAWING, laidOut, lineAtTop, PaneAnchor, type AnchorTarget } from '../../src/lib/reviews/pane-anchor';

vi.mock('svelte', () => ({ getContext: vi.fn(), setContext: vi.fn() }));

class FakePane {
  scrollTop = 0;
  scrollHeight = 100_000;
  readonly clientHeight = 600;
  readonly top = 100;
  readonly cards: FakeBlock[] = [];
  private readonly listeners = new Set<() => void>();
  getBoundingClientRect() {
    return { top: this.top, bottom: this.top + 600 };
  }
  addEventListener(_type: 'scroll', listener: () => void) {
    this.listeners.add(listener);
  }
  removeEventListener(_type: 'scroll', listener: () => void) {
    this.listeners.delete(listener);
  }
  scrolled() {
    for (const listener of this.listeners) listener();
  }
  querySelectorAll(selector: string) {
    return selector === '.review-file-card' ? this.cards : [];
  }
  querySelector() {
    return null;
  }
}

let boxesRead = 0;

class FakeBlock {
  readonly rows: FakeBlock[] = [];
  readonly drawing: FakeBlock[] = [];
  parentElement: unknown = 'the first column';
  constructor(
    private readonly pane: FakePane,
    public at: number,
    public height: number,
    private readonly attributes: Record<string, string> = {},
  ) {}
  getBoundingClientRect() {
    boxesRead++;
    const top = this.pane.top + this.at - this.pane.scrollTop;
    return { top, bottom: top + this.height };
  }
  getAttribute(name: string) {
    return this.attributes[name] ?? null;
  }
  querySelectorAll(selector: string) {
    if (selector === DRAWING) return this.drawing;
    return selector === '[data-at], [data-line]' ? this.rows : [];
  }
  querySelector(selector: string) {
    if (selector === DRAWING) return this.drawing[0] ?? null;
    const [, name, value] = /^\[([\w-]+)="(.*)"\]$/.exec(selector) ?? [];
    return this.rows.find((row) => name && row.getAttribute(name) === value) ?? null;
  }
}

let resized: () => void = () => {};
let mutated: () => void = () => {};
beforeEach(() => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(callback: () => void) {
        resized = callback;
      }
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal(
    'MutationObserver',
    class {
      constructor(callback: () => void) {
        mutated = callback;
      }
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(() => vi.unstubAllGlobals());

type Pick = (pane: FakePane) => AnchorTarget | null;
const anchorOn = (pane: FakePane, pick: Pick = () => null) => new PaneAnchor(pane, pick);

describe('the pane anchor', () => {
  test('an element held should be scrolled back to where it was when something above it grows', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const anchor = anchorOn(pane);
    anchor.hold(() => line);
    line.at += 146;
    resized();
    expect(line.getBoundingClientRect().top).toBe(600);
    expect(pane.scrollTop).toBe(146);
  });

  test('a change to what the pane holds should scroll the anchor back as its size change does', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const anchor = anchorOn(pane);
    anchor.hold(() => line);
    line.at -= 60;
    mutated();
    expect(line.getBoundingClientRect().top).toBe(600);
  });

  test('a change below the anchor should scroll nothing', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const anchor = anchorOn(pane);
    anchor.hold(() => line);
    line.height += 300;
    resized();
    expect(pane.scrollTop).toBe(0);
  });

  test('a change under half a pixel, nearer no other whole pixel, should write no scroll', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const anchor = anchorOn(pane);
    anchor.hold(() => line);
    line.at += 0.4;
    resized();
    expect(pane.scrollTop).toBe(0);
  });

  test('a change in fractions of a pixel should scroll to the nearest whole pixel, as the browser keeps no fraction', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const anchor = anchorOn(pane);
    anchor.hold(() => line);
    line.at += 146.6;
    resized();
    expect(pane.scrollTop).toBe(147);
  });

  test('its own scroll should keep the anchor, the reader’s should pick it again', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const other = new FakeBlock(pane, 900, 20);
    const pick = vi.fn(() => ({ find: () => other }));
    const anchor = anchorOn(pane, pick);
    anchor.hold(() => line);
    line.at += 50;
    resized();
    pane.scrolled();
    expect(pick).not.toHaveBeenCalled();
    pane.scrollTop += 300;
    pane.scrolled();
    expect(pick).toHaveBeenCalledOnce();
    other.at += 40;
    resized();
    expect(other.getBoundingClientRect().top).toBe(100 + 900 - 350);
  });

  test('a scroll its event has not told yet should not be undone by a change: the anchor is picked again', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const pick = vi.fn(() => ({ find: () => line }));
    const anchor = anchorOn(pane, pick);
    anchor.hold(() => line);
    pane.scrollTop = 120;
    line.at += 30;
    mutated();
    expect(pane.scrollTop).toBe(120);
    expect(pick).toHaveBeenCalledOnce();
  });

  test('a pane cut short under the anchor, pulled up to its end, should keep it and have it back in place when it grows again', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 5000, 20);
    const other = new FakeBlock(pane, 800, 20);
    const pick = vi.fn(() => ({ find: () => other }));
    pane.scrollTop = 4500;
    const anchor = anchorOn(pane, pick);
    anchor.hold(() => line);
    line.at -= 3000;
    pane.scrollHeight = 2800;
    pane.scrollTop = 2200;
    pane.scrolled();
    resized();
    expect(pick).not.toHaveBeenCalled();
    line.at += 3000;
    pane.scrollHeight = 5800;
    resized();
    expect(pane.scrollTop).toBe(4500);
    expect(line.getBoundingClientRect().top).toBe(600);
  });

  test('the reader scrolled to the pane’s end should have the anchor picked again', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    const pick = vi.fn(() => ({ find: () => line }));
    pane.scrollHeight = 2000;
    const anchor = anchorOn(pane, pick);
    anchor.hold(() => line);
    pane.scrollTop = 1400;
    pane.scrolled();
    expect(pick).toHaveBeenCalledOnce();
  });

  test('a line not drawn for a moment should hold its card in place until it is back, then the line', () => {
    const pane = new FakePane();
    const card = new FakeBlock(pane, 200, 2000);
    const line = new FakeBlock(pane, 500, 20);
    let shown: FakeBlock | null = line;
    const anchor = anchorOn(pane);
    anchor.hold(
      () => shown,
      () => card,
    );
    shown = null;
    card.at += 100;
    line.at += 100;
    mutated();
    expect(card.getBoundingClientRect().top).toBe(300);
    shown = line;
    line.at += 40;
    mutated();
    expect(line.getBoundingClientRect().top).toBe(600);
  });

  test('an anchor gone should be picked again and nothing scrolled', () => {
    const pane = new FakePane();
    const line = new FakeBlock(pane, 500, 20);
    let shown: FakeBlock | null = line;
    const pick = vi.fn(() => null);
    const anchor = anchorOn(pane, pick);
    anchor.hold(() => shown);
    shown = null;
    resized();
    expect(pick).toHaveBeenCalledOnce();
    expect(pane.scrollTop).toBe(0);
  });

  test('nothing held should scroll nothing', () => {
    const pane = new FakePane();
    anchorOn(pane);
    resized();
    expect(pane.scrollTop).toBe(0);
  });
});

describe('the line at the pane’s top', () => {
  const paneWith = () => {
    const pane = new FakePane();
    const above = new FakeBlock(pane, 0, 80, { 'data-file': 'a.md' });
    const card = new FakeBlock(pane, 80, 2000, { 'data-file': 'src/app.rs' });
    card.rows.push(
      new FakeBlock(pane, 80, 20, { 'data-at': 'n1' }),
      new FakeBlock(pane, 100, 20, { 'data-at': 'o2' }),
      new FakeBlock(pane, 120, 20, { 'data-at': 'n2' }),
    );
    pane.cards.push(above, card);
    return { pane, card };
  };

  test('the first line in sight of the first card in sight should be the anchor', () => {
    const { pane } = paneWith();
    pane.scrollTop = 105;
    const target = lineAtTop(pane);
    expect(target?.find()?.getAttribute('data-at')).toBe('o2');
    expect(target?.around?.()?.getAttribute('data-file')).toBe('src/app.rs');
  });

  test('the line should be found again by its side and number once redrawn, wherever its block is cut, and none while it is not', () => {
    const { pane, card } = paneWith();
    pane.scrollTop = 105;
    const { find } = lineAtTop(pane)!;
    card.rows.splice(0, card.rows.length);
    expect(find()).toBeNull();
    card.rows.push(
      new FakeBlock(pane, 300, 20, { 'data-at': 'n1' }),
      new FakeBlock(pane, 320, 20, { 'data-at': 'o2' }),
    );
    expect(find()).toBe(card.rows[1]);
  });

  test('a split diff’s line should be of its first column, the other column’s lines not read', () => {
    const { pane, card } = paneWith();
    const other = new FakeBlock(pane, 80, 20, { 'data-at': 'n1' });
    other.parentElement = 'the second column';
    card.rows.push(other);
    pane.scrollTop = 105;
    expect(lineAtTop(pane)?.find()?.getAttribute('data-at')).toBe('o2');
  });

  test('the line in sight of a long diff should be found reading a few boxes, not every line above it', () => {
    const pane = new FakePane();
    const card = new FakeBlock(pane, 0, 200_000, { 'data-file': 'src/long.rs' });
    card.rows.push(
      ...Array.from({ length: 10_000 }, (_, i) => new FakeBlock(pane, i * 20, 20, { 'data-at': `n${i}` })),
    );
    pane.cards.push(card);
    pane.scrollTop = 150_010;
    boxesRead = 0;
    const target = lineAtTop(pane);
    expect(target?.find()?.getAttribute('data-at')).toBe('n7500');
    expect(boxesRead).toBeLessThan(40);
  });

  test('a rendered document’s line should be the anchor as a diff’s row is', () => {
    const pane = new FakePane();
    const card = new FakeBlock(pane, 0, 2000, { 'data-file': 'docs/a.md' });
    card.rows.push(new FakeBlock(pane, 0, 30, { 'data-line': '1' }), new FakeBlock(pane, 30, 30, { 'data-line': '4' }));
    pane.cards.push(card);
    pane.scrollTop = 35;
    const { find } = lineAtTop(pane)!;
    card.rows.splice(0, 2, new FakeBlock(pane, 60, 30, { 'data-line': '4' }));
    expect(find()?.getAttribute('data-line')).toBe('4');
  });

  test('a line whose card is being drawn again should not be found until it is drawn, its card holding meanwhile', () => {
    const { pane, card } = paneWith();
    pane.scrollTop = 105;
    const target = lineAtTop(pane)!;
    card.drawing.push(new FakeBlock(pane, 80, 0));
    expect(target.find()).toBeNull();
    expect(target.around?.()).toBe(card);
    card.drawing.splice(0);
    expect(target.find()?.getAttribute('data-at')).toBe('o2');
  });

  test('a card being drawn should be the anchor itself, its lines not laid out yet', () => {
    const { pane, card } = paneWith();
    pane.scrollTop = 105;
    card.drawing.push(new FakeBlock(pane, 80, 0));
    const target = lineAtTop(pane);
    expect(target?.find()).toBe(card);
    expect(target?.around).toBeUndefined();
  });

  test('a card with no line in sight should be the anchor itself', () => {
    const { pane, card } = paneWith();
    pane.scrollTop = 1000;
    const target = lineAtTop(pane);
    expect(target?.find()).toBe(card);
    expect(target?.around).toBeUndefined();
  });

  test('no card in sight should give no anchor', () => {
    const pane = new FakePane();
    expect(lineAtTop(pane)).toBeNull();
  });
});

describe('a line laid out', () => {
  const lineIn = (card: FakeBlock | null) => ({ closest: () => card }) as unknown as Element;

  test('a line in a drawn card should be itself', () => {
    const line = lineIn(new FakeBlock(new FakePane(), 0, 100));
    expect(laidOut(line)).toBe(line);
  });

  test('a line in a card being drawn, or in no card, or none, should be none', () => {
    const card = new FakeBlock(new FakePane(), 0, 100);
    card.drawing.push(new FakeBlock(new FakePane(), 0, 0));
    expect(laidOut(lineIn(card))).toBeNull();
    expect(laidOut(lineIn(null))).toBeNull();
    expect(laidOut(null)).toBeNull();
  });
});
