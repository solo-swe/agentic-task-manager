import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { DRAWING, laidOut, lineAtTop, PaneAnchor, type AnchorTarget } from '../../src/lib/reviews/pane-anchor';

vi.mock('svelte', () => ({ getContext: vi.fn(), setContext: vi.fn() }));

class FakePane {
  scrollTop = 0;
  scrollHeight = 100_000;
  readonly clientHeight = 600;
  readonly top = 100;
  readonly cards: FakeBlock[] = [];
  private readonly listeners = new Map<string, Set<(event: Event) => void>>();
  getBoundingClientRect() {
    return { top: this.top, bottom: this.top + 600 };
  }
  addEventListener(type: string, listener: (event: Event) => void) {
    this.listeners.set(type, (this.listeners.get(type) ?? new Set()).add(listener));
  }
  removeEventListener(type: string, listener: (event: Event) => void) {
    this.listeners.get(type)?.delete(listener);
  }
  dispatch(type: string, target: unknown = this) {
    for (const listener of this.listeners.get(type) ?? []) listener({ type, target } as unknown as Event);
  }
  scrolled() {
    this.dispatch('scroll');
  }
  listening() {
    return Array.from(this.listeners.values()).reduce((n, set) => n + set.size, 0);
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
  readonly children: FakeBlock[] = [];
  readonly drawing: FakeBlock[] = [];
  parentElement: FakeBlock | null = null;
  constructor(
    private readonly pane: FakePane,
    public at: number,
    public height: number,
    private readonly attributes: Record<string, string> = {},
  ) {}
  add(...children: FakeBlock[]) {
    for (const child of children) child.parentElement = this;
    this.children.push(...children);
    return this;
  }
  clear() {
    this.children.splice(0);
  }
  getBoundingClientRect() {
    boxesRead++;
    const top = this.pane.top + this.at - this.pane.scrollTop;
    return { top, bottom: top + this.height };
  }
  getAttribute(name: string) {
    return this.attributes[name] ?? null;
  }
  private get isLine() {
    return this.getAttribute('data-at') !== null || this.getAttribute('data-line') !== null;
  }
  private descendants(): FakeBlock[] {
    return this.children.flatMap((child) => [child, ...child.descendants()]);
  }
  querySelectorAll(selector: string) {
    if (selector === '.diff-run') return this.descendants().filter((b) => b.getAttribute('class') === 'diff-run');
    if (selector === ':scope > [data-at], :scope > [data-line]') return this.children.filter((b) => b.isLine);
    return [];
  }
  querySelector(selector: string) {
    if (selector === DRAWING) return this.drawing[0] ?? null;
    if (selector === '[data-at], [data-line]') return this.descendants().find((b) => b.isLine) ?? null;
    const [, name, value] = /^\[([\w-]+)="(.*)"\]$/.exec(selector) ?? [];
    return this.descendants().find((b) => name && b.getAttribute(name) === value) ?? null;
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
let clock = 0;
const anchorOn = (pane: FakePane, pick: Pick = () => null) => new PaneAnchor(pane, pick, () => clock);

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

  describe('a scroll up', () => {
    const scrolledUp = (before?: (pane: FakePane) => void) => {
      clock = 10_000;
      const pane = new FakePane();
      const line = new FakeBlock(pane, 5000, 20);
      const other = new FakeBlock(pane, 800, 20);
      const pick = vi.fn(() => ({ find: () => other }));
      pane.scrollTop = 4500;
      const anchor = anchorOn(pane, pick);
      anchor.hold(() => line);
      before?.(pane);
      line.at += 313;
      pane.scrollTop = 4187;
      resized();
      return { pane, line, pick };
    };

    test('with nothing of the reader’s before it should keep the anchor where it was, as the browser pulled the pane up', () => {
      const { pane, line, pick } = scrolledUp();
      expect(pick).not.toHaveBeenCalled();
      expect(pane.scrollTop).toBe(4813);
      expect(line.getBoundingClientRect().top).toBe(600);
    });

    for (const input of ['wheel', 'keydown', 'touchmove'])
      test(`just after a ${input} should be the reader’s, the anchor picked again`, () => {
        const { pick } = scrolledUp((pane) => {
          pane.dispatch(input);
          clock += 999;
        });
        expect(pick).toHaveBeenCalledOnce();
      });

    test('a second after the reader’s last input should be the browser’s again', () => {
      const { pick } = scrolledUp((pane) => {
        pane.dispatch('wheel');
        clock += 1000;
      });
      expect(pick).not.toHaveBeenCalled();
    });

    test('while a pointer is held on the pane (the scroll bar dragged) should be the reader’s, however long, until it is let go', () => {
      const held = scrolledUp((pane) => {
        pane.dispatch('pointerdown');
        clock += 60_000;
      });
      expect(held.pick).toHaveBeenCalledOnce();
      const letGo = scrolledUp((pane) => {
        pane.dispatch('pointerdown');
        pane.dispatch('pointerup');
        clock += 60_000;
      });
      expect(letGo.pick).not.toHaveBeenCalled();
    });

    test('just after a pointer is pressed on what the pane holds (a line picked) should be the browser’s, the anchor kept', () => {
      const { pane, pick } = scrolledUp((p) => p.dispatch('pointerdown', new FakeBlock(p, 0, 20)));
      expect(pick).not.toHaveBeenCalled();
      expect(pane.scrollTop).toBe(4813);
    });

    test('just after a wheel but with a place held since should be the browser’s, the anchor kept', () => {
      clock = 10_000;
      const pane = new FakePane();
      const line = new FakeBlock(pane, 5000, 20);
      const pick = vi.fn(() => ({ find: () => line }));
      pane.scrollTop = 4500;
      const anchor = anchorOn(pane, pick);
      pane.dispatch('wheel');
      clock += 10;
      anchor.hold(() => line);
      line.at += 313;
      pane.scrollTop = 4187;
      resized();
      expect(pick).not.toHaveBeenCalled();
      expect(pane.scrollTop).toBe(4813);
    });

    const untold = (changedBefore: boolean) => {
      clock = 10_000;
      const pane = new FakePane();
      const line = new FakeBlock(pane, 5000, 20);
      const pick = vi.fn(() => ({ find: () => line }));
      pane.scrollTop = 4500;
      const anchor = anchorOn(pane, pick);
      anchor.hold(() => line);
      if (changedBefore) resized();
      clock += 16;
      pane.scrollTop = 4200;
      pane.scrolled();
      return pick;
    };

    test('told by its scroll event with no change just before it should be somebody’s (the browser’s find), the anchor picked again', () => {
      expect(untold(false)).toHaveBeenCalledOnce();
    });

    test('told by its scroll event just after a change should be the browser pulling the pane up, the anchor kept', () => {
      expect(untold(true)).not.toHaveBeenCalled();
    });

    test('its listeners should all go with the anchor', () => {
      const pane = new FakePane();
      const anchor = anchorOn(pane);
      expect(pane.listening()).toBe(7);
      anchor.destroy();
      expect(pane.listening()).toBe(0);
    });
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
    const column = new FakeBlock(pane, 80, 60).add(
      new FakeBlock(pane, 80, 20, { 'data-at': 'n1' }),
      new FakeBlock(pane, 100, 20, { 'data-at': 'o2' }),
      new FakeBlock(pane, 120, 20, { 'data-at': 'n2' }),
    );
    const run = new FakeBlock(pane, 80, 60, { class: 'diff-run' }).add(column);
    card.add(run);
    pane.cards.push(above, card);
    return { pane, card, run, column };
  };

  test('the first line in sight of the first card in sight should be the anchor', () => {
    const { pane } = paneWith();
    pane.scrollTop = 105;
    const target = lineAtTop(pane);
    expect(target?.find()?.getAttribute('data-at')).toBe('o2');
    expect(target?.around?.()?.getAttribute('data-file')).toBe('src/app.rs');
  });

  test('the line should be found again by its side and number once redrawn, wherever its block is cut, and none while it is not', () => {
    const { pane, card, run } = paneWith();
    pane.scrollTop = 105;
    const { find } = lineAtTop(pane)!;
    card.clear();
    expect(find()).toBeNull();
    const joined = new FakeBlock(pane, 300, 40).add(
      new FakeBlock(pane, 300, 20, { 'data-at': 'n1' }),
      new FakeBlock(pane, 320, 20, { 'data-at': 'o2' }),
    );
    card.add(run);
    run.clear();
    run.add(joined);
    expect(find()).toBe(joined.children[1]);
  });

  test('a split diff’s line should be of its first column, the other column’s lines not read', () => {
    const { pane, run } = paneWith();
    run.add(new FakeBlock(pane, 80, 60).add(new FakeBlock(pane, 80, 20, { 'data-at': 'n1' })));
    pane.scrollTop = 105;
    expect(lineAtTop(pane)?.find()?.getAttribute('data-at')).toBe('o2');
  });

  test('a line past the file’s first run should be found in the run in sight', () => {
    const { pane, card } = paneWith();
    const later = new FakeBlock(pane, 400, 40).add(
      new FakeBlock(pane, 400, 20, { 'data-at': 'n30' }),
      new FakeBlock(pane, 420, 20, { 'data-at': 'n31' }),
    );
    card.add(new FakeBlock(pane, 400, 40, { class: 'diff-run' }).add(later));
    pane.scrollTop = 425;
    expect(lineAtTop(pane)?.find()?.getAttribute('data-at')).toBe('n31');
  });

  test('the pane’s top at the foot of a run, below its last line, should give the next run’s first line', () => {
    const { pane, card, run } = paneWith();
    run.height = 68;
    const next = new FakeBlock(pane, 148, 40).add(
      new FakeBlock(pane, 148, 20, { 'data-at': 'n40' }),
      new FakeBlock(pane, 168, 20, { 'data-at': 'n41' }),
    );
    card.add(new FakeBlock(pane, 148, 40, { class: 'diff-run' }).add(next));
    pane.scrollTop = 143;
    expect(lineAtTop(pane)?.find()?.getAttribute('data-at')).toBe('n40');
  });

  test('the line in sight of a long diff should be found reading a few boxes, not every line above it', () => {
    const pane = new FakePane();
    const card = new FakeBlock(pane, 0, 200_000, { 'data-file': 'src/long.rs' });
    for (let r = 0; r < 100; r++) {
      const column = new FakeBlock(pane, r * 2000, 2000).add(
        ...Array.from({ length: 100 }, (_, i) => {
          const n = r * 100 + i;
          return new FakeBlock(pane, n * 20, 20, { 'data-at': `n${n}` });
        }),
      );
      card.add(new FakeBlock(pane, r * 2000, 2000, { class: 'diff-run' }).add(column));
    }
    pane.cards.push(card);
    pane.scrollTop = 150_010;
    boxesRead = 0;
    const target = lineAtTop(pane);
    expect(boxesRead).toBeLessThan(40);
    expect(target?.find()?.getAttribute('data-at')).toBe('n7500');
  });

  test('a rendered document’s line should be the anchor as a diff’s row is', () => {
    const pane = new FakePane();
    const card = new FakeBlock(pane, 0, 2000, { 'data-file': 'docs/a.md' });
    const page = new FakeBlock(pane, 0, 2000).add(
      new FakeBlock(pane, 0, 30, { 'data-line': '1' }),
      new FakeBlock(pane, 30, 30, { 'data-line': '4' }),
    );
    card.add(page);
    pane.cards.push(card);
    pane.scrollTop = 35;
    const { find } = lineAtTop(pane)!;
    page.clear();
    page.add(new FakeBlock(pane, 60, 30, { 'data-line': '4' }));
    expect(find()?.getAttribute('data-line')).toBe('4');
  });

  test('a line whose card is being drawn again should not be found until it is drawn, its card holding meanwhile', () => {
    const { pane, card } = paneWith();
    anchorOn(pane);
    pane.scrollTop = 105;
    const target = lineAtTop(pane)!;
    card.drawing.push(new FakeBlock(pane, 80, 0));
    mutated();
    expect(target.find()).toBeNull();
    expect(target.around?.()).toBe(card);
    card.drawing.splice(0);
    mutated();
    expect(target.find()?.getAttribute('data-at')).toBe('o2');
  });

  test('whether a card is being drawn should be asked once until something in the pane changes', () => {
    const { pane, card } = paneWith();
    anchorOn(pane);
    mutated();
    pane.scrollTop = 105;
    const asked = vi.spyOn(card, 'querySelector');
    const target = lineAtTop(pane)!;
    target.find();
    target.find();
    const drawingAsked = () => asked.mock.calls.filter(([selector]) => selector === DRAWING).length;
    expect(drawingAsked()).toBe(1);
    mutated();
    target.find();
    expect(drawingAsked()).toBe(2);
  });

  test('whether a card is being drawn should be asked again after the pane is watched anew, as changes not told yet are dropped', () => {
    const { pane, card } = paneWith();
    const anchor = anchorOn(pane);
    mutated();
    pane.scrollTop = 105;
    const asked = vi.spyOn(card, 'querySelector');
    const target = lineAtTop(pane)!;
    target.find();
    anchor.watch([], {} as Node);
    target.find();
    expect(asked.mock.calls.filter(([selector]) => selector === DRAWING)).toHaveLength(2);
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
