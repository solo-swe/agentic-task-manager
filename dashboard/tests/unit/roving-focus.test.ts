import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { type ItemBox, focusMoveOf, nextItem, rovingFocus } from '../../src/lib/roving-focus';

const box = (left: number, top: number, width = 100, height = 40): ItemBox => ({ left, top, width, height });

describe('focusMoveOf', () => {
  it.each([
    ['ArrowUp', 'up'],
    ['ArrowDown', 'down'],
    ['ArrowLeft', 'left'],
    ['ArrowRight', 'right'],
    ['Home', 'first'],
    ['End', 'last'],
    ['Enter', null],
    ['a', null],
  ])('%s should ask for %j', (key, move) => {
    expect(focusMoveOf(key)).toBe(move);
  });
});

describe('nextItem in a grid of three by two', () => {
  const grid = [box(0, 0), box(120, 0), box(240, 0), box(0, 60), box(120, 60), box(240, 60)];

  it.each([
    [0, 'right', 1],
    [1, 'right', 2],
    [2, 'right', null],
    [1, 'left', 0],
    [0, 'left', null],
    [1, 'down', 4],
    [4, 'up', 1],
    [1, 'up', null],
    [4, 'down', null],
    [4, 'first', 0],
    [1, 'last', 5],
  ] as const)('from %i, %s should go to %j', (from, move, to) => {
    expect(nextItem(grid, from, move)).toBe(to);
  });
});

describe('nextItem in columns of different heights', () => {
  const columns = [box(0, 0), box(0, 50), box(0, 400), box(200, 0), box(200, 60)];

  it('down should stay in its column even past a gap, rather than cross to a nearer card beside it', () => {
    expect(nextItem(columns, 1, 'down')).toBe(2);
  });

  it('right should go to the card beside it at about the same height', () => {
    expect(nextItem(columns, 1, 'right')).toBe(4);
    expect(nextItem(columns, 2, 'right')).toBe(4);
  });

  it('left from the next column should come back to the nearest card', () => {
    expect(nextItem(columns, 3, 'left')).toBe(0);
  });
});

describe('nextItem in a list', () => {
  const list = [box(0, 0, 600, 30), box(0, 30, 600, 30), box(0, 60, 600, 30)];

  it('down and up should walk the rows, and sideways should go nowhere', () => {
    expect(nextItem(list, 0, 'down')).toBe(1);
    expect(nextItem(list, 2, 'up')).toBe(1);
    expect(nextItem(list, 1, 'right')).toBeNull();
    expect(nextItem(list, 1, 'left')).toBeNull();
  });
});

describe('nextItem with ties and no items', () => {
  it('two items as near should go to the first of them', () => {
    expect(nextItem([box(100, 0), box(0, 100), box(200, 100)], 0, 'down')).toBe(1);
  });

  it('no items should go nowhere', () => {
    expect(nextItem([], 0, 'first')).toBeNull();
    expect(nextItem([], 0, 'down')).toBeNull();
  });
});

type Handler = (event: unknown) => void;

class FakeNode {
  parentElement: FakeNode | null = null;
  children: FakeNode[] = [];
  scrolled: ScrollIntoViewOptions | null = null;
  constructor(
    readonly tagName = 'DIV',
    readonly selectors: string[] = [],
    readonly rect: ItemBox = box(0, 0),
  ) {}
  add(...children: FakeNode[]) {
    for (const child of children) {
      child.parentElement = this;
      this.children.push(child);
    }
    return this;
  }
  contains(other: FakeNode): boolean {
    return other === this || this.children.some((child) => child.contains(other));
  }
  matches(selector: string) {
    return this.selectors.includes(selector);
  }
  getBoundingClientRect() {
    return this.rect;
  }
  scrollIntoView(options: ScrollIntoViewOptions) {
    this.scrolled = options;
  }
}

const FIELDS = 'input, textarea, select, [contenteditable]:not([contenteditable="false"])';

class FakeItem extends FakeNode {
  tabIndex = 0;
  focused = false;
  clicked = 0;
  constructor(tagName: string, rect: ItemBox, selectors: string[] = []) {
    super(tagName, selectors, rect);
  }
  focus() {
    this.focused = true;
  }
  click() {
    this.clicked += 1;
  }
}

class FakeGroup extends FakeNode {
  items: FakeItem[] = [];
  onScreen = { left: 0, top: 0, right: 400, bottom: 300 };
  handlers = new Map<string, Handler>();
  querySelectorAll() {
    return this.items;
  }
  getBoundingClientRect() {
    return { ...this.onScreen, width: 0, height: 0 };
  }
  addEventListener(type: string, handler: Handler) {
    this.handlers.set(type, handler);
  }
  removeEventListener(type: string) {
    this.handlers.delete(type);
  }
  key(key: string, target: unknown, held: Partial<KeyboardEvent> = {}) {
    const event = { key, target, defaultPrevented: false, preventDefault: vi.fn(), ...held };
    this.handlers.get('keydown')?.(event);
    return event;
  }
  focusIn(target: unknown) {
    this.handlers.get('focusin')?.({ target });
  }
}

class FakeDocument {
  body = new FakeNode('BODY');
  handlers = new Map<string, Handler>();
  atMiddle: FakeNode | null = null;
  elementFromPoint() {
    return this.atMiddle;
  }
  addEventListener(type: string, handler: Handler) {
    this.handlers.set(type, handler);
  }
  removeEventListener(type: string) {
    this.handlers.delete(type);
  }
  key(key: string, target: unknown = this.body) {
    const event = { key, target, defaultPrevented: false, preventDefault: vi.fn() };
    this.handlers.get('keydown')?.(event);
    return event;
  }
}

let page: FakeDocument;
beforeEach(() => {
  page = new FakeDocument();
  vi.stubGlobal('document', page);
  vi.stubGlobal('innerWidth', 1000);
  vi.stubGlobal('innerHeight', 800);
  vi.stubGlobal(
    'MutationObserver',
    class {
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(() => vi.unstubAllGlobals());

describe('rovingFocus on a group of cards', () => {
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
  afterEach(() => (observers.length = 0));

  let group: FakeGroup;
  let detach: () => void;
  beforeEach(() => {
    vi.stubGlobal('MutationObserver', FakeObserver);
    group = new FakeGroup();
    group.items = [
      new FakeItem('DIV', box(0, 0)),
      new FakeItem('DIV', box(120, 0)),
      new FakeItem('BUTTON', box(0, 60)),
    ];
    group.add(...group.items);
    detach = rovingFocus('.task-card')(group as unknown as HTMLElement);
  });

  it('the group should be one Tab stop, on its first card until another is focused', () => {
    expect(group.items.map((item) => item.tabIndex)).toEqual([0, -1, -1]);
    group.focusIn(group.items[1]);
    expect(group.items.map((item) => item.tabIndex)).toEqual([-1, 0, -1]);
  });

  it('an arrow should focus the nearest card that way and scroll it into view, taking the key', () => {
    const event = group.key('ArrowRight', group.items[0]);
    expect(group.items[1].focused).toBe(true);
    expect(group.items[1].scrolled).toEqual({ block: 'nearest', inline: 'nearest' });
    expect(event.preventDefault).toHaveBeenCalled();
  });

  it('an arrow toward no card should keep the focus and still take the key', () => {
    const event = group.key('ArrowUp', group.items[0]);
    expect(group.items.some((item) => item.focused)).toBe(false);
    expect(event.preventDefault).toHaveBeenCalled();
  });

  it('Home on the first card should move nothing', () => {
    group.key('Home', group.items[0]);
    expect(group.items[0].focused).toBe(false);
  });

  it('Enter and Space should open a card as a button does, and leave a real button to itself', () => {
    group.key('Enter', group.items[0]);
    group.key(' ', group.items[1]);
    const onButton = group.key('Enter', group.items[2]);
    expect(group.items.map((item) => item.clicked)).toEqual([1, 1, 0]);
    expect(onButton.preventDefault).not.toHaveBeenCalled();
  });

  it('a key typed in a field, or with a modifier held, or taken already, should move nothing', () => {
    const field = new FakeNode('INPUT', [FIELDS]);
    group.items[0].add(field);
    group.key('ArrowRight', field);
    group.key('ArrowRight', group.items[0], { metaKey: true });
    group.key('ArrowRight', group.items[0], { altKey: true });
    group.key('ArrowRight', group.items[0], { ctrlKey: true });
    group.key('ArrowRight', group.items[0], { defaultPrevented: true });
    group.key('x', group.items[0]);
    expect(group.items.some((item) => item.focused || item.clicked)).toBe(false);
  });

  it('a focus outside the cards should change no Tab stop', () => {
    group.focusIn(new FakeNode('INPUT'));
    expect(group.items.map((item) => item.tabIndex)).toEqual([0, -1, -1]);
  });

  it('the focused card leaving should give the Tab stop to the first card, as cards change', () => {
    group.focusIn(group.items[1]);
    group.items = [group.items[0], group.items[2]];
    observers[0].callback();
    expect(group.items.map((item) => item.tabIndex)).toEqual([0, -1]);
  });

  it('detaching should stop listening and watching, on the page too', () => {
    detach();
    expect(group.handlers.size).toBe(0);
    expect(page.handlers.size).toBe(0);
    expect(observers.every((observer) => observer.disconnected)).toBe(true);
  });
});

describe('rovingFocus on cards with a link beside their item', () => {
  let group: FakeGroup;
  let beside: FakeNode;
  let cards: FakeNode[];
  beforeEach(() => {
    group = new FakeGroup();
    group.items = [new FakeItem('A', box(0, 0)), new FakeItem('A', box(0, 60))];
    beside = new FakeNode('A');
    cards = [new FakeNode('DIV', [], box(0, 0, 300, 50)), new FakeNode('DIV', [], box(0, 60, 300, 50))];
    group.add(cards[0].add(group.items[0], beside), cards[1].add(group.items[1]));
    rovingFocus('.card-link')(group as unknown as HTMLElement);
  });

  it('an arrow on the link should move as from its card, scrolling the whole next card into view', () => {
    const event = group.key('ArrowDown', beside);
    expect(group.items.map((item) => item.focused)).toEqual([false, true]);
    expect(cards[1].scrolled).toEqual({ block: 'nearest', inline: 'nearest' });
    expect(event.preventDefault).toHaveBeenCalled();
  });

  it('an arrow toward no card should bring the focus from the link to its card', () => {
    group.key('ArrowUp', beside);
    expect(group.items.map((item) => item.focused)).toEqual([true, false]);
  });

  it('Enter on the link should be left to the link', () => {
    const event = group.key('Enter', beside);
    expect(group.items[0].clicked).toBe(0);
    expect(event.preventDefault).not.toHaveBeenCalled();
  });
});

describe('rovingFocus on a list whose items are names of different widths', () => {
  it('down should go to the next card, measured by the cards rather than by the names', () => {
    const group = new FakeGroup();
    group.items = [
      new FakeItem('A', box(0, 0, 40, 20)),
      new FakeItem('A', box(0, 60, 400, 20)),
      new FakeItem('A', box(0, 120, 40, 20)),
    ];
    group.add(...group.items.map((item, at) => new FakeNode('DIV', [], box(0, at * 60, 500, 50)).add(item)));
    rovingFocus('.task-name')(group as unknown as HTMLElement);
    group.key('ArrowDown', group.items[0]);
    expect(group.items.map((item) => item.focused)).toEqual([false, true, false]);
  });
});

describe('rovingFocus on a column holding several cards', () => {
  it('a key on the column itself should move nothing', () => {
    const group = new FakeGroup();
    group.items = [new FakeItem('A', box(0, 0)), new FakeItem('A', box(0, 60))];
    const column = new FakeNode().add(...group.items);
    group.add(column);
    rovingFocus('.card-link')(group as unknown as HTMLElement);
    const event = group.key('ArrowDown', column);
    expect(group.items.some((item) => item.focused)).toBe(false);
    expect(event.preventDefault).not.toHaveBeenCalled();
  });
});

describe('rovingFocus with nothing focused on the page', () => {
  let group: FakeGroup;
  beforeEach(() => {
    group = new FakeGroup();
    group.items = [new FakeItem('A', box(0, 0)), new FakeItem('A', box(0, 60))];
    group.add(...group.items);
    rovingFocus('.card-link')(group as unknown as HTMLElement);
  });

  it('an arrow should focus the card focused last, scrolled into view, taking the key', () => {
    group.focusIn(group.items[1]);
    group.items[1].focused = false;
    const event = page.key('ArrowDown');
    expect(group.items.map((item) => item.focused)).toEqual([false, true]);
    expect(group.items[1].scrolled).toEqual({ block: 'nearest', inline: 'nearest' });
    expect(event.preventDefault).toHaveBeenCalled();
  });

  it('with no card focused yet, an arrow should focus the first', () => {
    page.key('ArrowRight');
    expect(group.items.map((item) => item.focused)).toEqual([true, false]);
  });

  it('with the group under a panel, an arrow should be left to the page', () => {
    page.atMiddle = new FakeNode();
    const event = page.key('ArrowDown');
    expect(group.items.some((item) => item.focused)).toBe(false);
    expect(event.preventDefault).not.toHaveBeenCalled();
  });

  it('with the group out of sight, an arrow should be left to the page', () => {
    group.onScreen = { left: 0, top: 900, right: 400, bottom: 1200 };
    page.key('ArrowDown');
    expect(group.items.some((item) => item.focused)).toBe(false);
  });

  it('with what is at its middle its own, an arrow should still focus a card', () => {
    page.atMiddle = group.items[0];
    page.key('ArrowDown');
    expect(group.items[0].focused).toBe(true);
  });

  it('another key, or a key with a focus elsewhere, should be left to the page', () => {
    page.key('x');
    page.key('ArrowDown', new FakeNode('BUTTON'));
    expect(group.items.some((item) => item.focused)).toBe(false);
  });
});

describe('rovingFocus arriving on a group', () => {
  const arrive = (arriveOn?: string) => {
    const group = new FakeGroup();
    group.items = [
      new FakeItem('A', box(0, 0)),
      new FakeItem('A', box(120, 0), ['.last']),
      new FakeItem('A', box(240, 0)),
    ];
    group.add(...group.items);
    rovingFocus('.tile', arriveOn)(group as unknown as HTMLElement);
    return group;
  };

  it('the card matching it should take the focus, scrolled into view', () => {
    const group = arrive('.last');
    expect(group.items.map((item) => item.focused)).toEqual([false, true, false]);
    expect(group.items[1].scrolled).toEqual({ block: 'nearest', inline: 'nearest' });
  });

  it('with no card matching it, the first card should take the focus', () => {
    expect(arrive('.active').items.map((item) => item.focused)).toEqual([true, false, false]);
  });

  it('without it, no card should take the focus', () => {
    expect(arrive().items.some((item) => item.focused)).toBe(false);
  });

  it('with no cards, nothing should take the focus', () => {
    const group = new FakeGroup();
    expect(() => rovingFocus('.tile', '.last')(group as unknown as HTMLElement)).not.toThrow();
  });
});

describe('rovingFocus on an empty group', () => {
  it('should set no Tab stop and take no key, on the group or the page', () => {
    const group = new FakeGroup();
    rovingFocus('.task-card')(group as unknown as HTMLElement);
    expect(group.key('ArrowDown', new FakeNode()).preventDefault).not.toHaveBeenCalled();
    expect(page.key('ArrowDown').preventDefault).not.toHaveBeenCalled();
  });
});
