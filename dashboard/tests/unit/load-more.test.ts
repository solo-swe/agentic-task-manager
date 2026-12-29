import { afterEach, describe, expect, it, vi } from 'vitest';
import type { GroupPages } from '../../src/lib/tasks/list-source.svelte';
import { inView, loadMore, onScreen, onScreenTogether, scrollParent } from '../../src/lib/tasks/load-more';

class FakeObserver {
  static made: FakeObserver[] = [];
  observed: unknown[] = [];
  disconnected = false;
  constructor(
    readonly callback: (entries: { isIntersecting: boolean; target?: unknown }[]) => void,
    readonly options?: IntersectionObserverInit,
  ) {
    FakeObserver.made.push(this);
  }
  observe(node: unknown) {
    this.observed.push(node);
  }
  unobserve(node: unknown) {
    this.observed = this.observed.filter((n) => n !== node);
  }
  disconnect() {
    this.disconnected = true;
  }
  see(isIntersecting = true) {
    this.callback([{ isIntersecting }]);
  }
  seeThese(...targets: unknown[]) {
    this.callback(targets.map((target) => ({ isIntersecting: true, target })));
  }
}

const node = {} as HTMLElement;
const pagesOf = () => ({ next: vi.fn(async () => {}) }) as unknown as GroupPages & { next: ReturnType<typeof vi.fn> };

afterEach(() => {
  vi.unstubAllGlobals();
  FakeObserver.made = [];
});

describe('loadMore', () => {
  it('asks the next page each time the end comes into view, of the pages it was last given; stops when destroyed', () => {
    vi.stubGlobal('IntersectionObserver', FakeObserver);
    const [first, second] = [pagesOf(), pagesOf()];
    const action = loadMore(node, first)!;
    const seen = FakeObserver.made[0];
    expect(seen.observed).toEqual([node]);
    seen.see(false);
    expect(first.next).not.toHaveBeenCalled();
    seen.see();
    expect(first.next).toHaveBeenCalledTimes(1);
    action.update(second);
    seen.see();
    expect(second.next).toHaveBeenCalledTimes(1);
    action.destroy();
    expect(seen.disconnected).toBe(true);
  });

  it('where the browser can’t tell, nothing: the button loads more on a click', () => {
    vi.stubGlobal('IntersectionObserver', undefined);
    expect(loadMore(node, pagesOf())).toBeUndefined();
  });
});

describe('onScreenTogether', () => {
  it('tells the keys of the elements that came into view together at once, each once, by its key as last given', () => {
    vi.stubGlobal('IntersectionObserver', FakeObserver);
    const shown = vi.fn();
    const watch = onScreenTogether(shown);
    const [a, b, c] = [{}, {}, {}] as HTMLElement[];
    watch(a, 'S1');
    const second = watch(b, 'S2')!;
    const third = watch(c, 'S3')!;
    const seen = FakeObserver.made[0];
    expect(FakeObserver.made).toHaveLength(1);
    expect(seen.options).toEqual({ root: null, rootMargin: '100% 0px' });
    second.update('S2');
    second.update('Backlog');
    seen.seeThese(a, b);
    expect(shown.mock.calls).toEqual([[['S1', 'Backlog']]]);
    expect(seen.observed).toEqual([c]);
    third.destroy();
    seen.seeThese(c);
    expect(shown).toHaveBeenCalledTimes(1);
  });

  it('watches within the element its nodes scroll in: their nearest ancestor that scrolls, else the page', () => {
    const overflow = new Map<unknown, string>();
    vi.stubGlobal('getComputedStyle', (el: unknown) => ({ overflowY: overflow.get(el) ?? 'visible' }));
    const page = { parentElement: null };
    const panel = { parentElement: page };
    const group = { parentElement: { parentElement: panel } } as unknown as HTMLElement;
    expect(scrollParent(group)).toBeNull();
    overflow.set(panel, 'auto');
    expect(scrollParent(group)).toBe(panel);
    overflow.set(page, 'scroll');
    expect(scrollParent(group)).toBe(panel);
  });

  it('the keys in the view are told at once, those only near it a frame later', () => {
    vi.stubGlobal('IntersectionObserver', FakeObserver);
    const frames: (() => void)[] = [];
    vi.stubGlobal('requestAnimationFrame', (run: () => void) => frames.push(run));
    const shown = vi.fn();
    const watch = onScreenTogether(shown);
    const [seenNow, near] = [{}, {}] as HTMLElement[];
    watch(seenNow, 'S1');
    watch(near, 'S2');
    const rootBounds = { top: -900, bottom: 1800, height: 2700 };
    FakeObserver.made[0].callback([
      { isIntersecting: true, target: seenNow, boundingClientRect: { top: 100, bottom: 600 }, rootBounds },
      { isIntersecting: true, target: near, boundingClientRect: { top: 1000, bottom: 1500 }, rootBounds },
    ] as never);
    expect(shown.mock.calls).toEqual([[['S1']]]);
    frames.forEach((run) => run());
    expect(shown.mock.calls).toEqual([[['S1']], [['S2']]]);
  });

  it('an entry is in the view when it crosses the middle third of its root’s bounds, or when they are unknown', () => {
    const entry = (top: number, bottom: number) =>
      ({ boundingClientRect: { top, bottom }, rootBounds: { top: 0, bottom: 300, height: 300 } }) as never;
    expect([entry(50, 150), entry(150, 250), entry(0, 100), entry(200, 300), entry(0, 300)].map(inView)).toEqual([
      true,
      true,
      false,
      false,
      true,
    ]);
    expect(inView({ boundingClientRect: { top: 5000, bottom: 6000 }, rootBounds: null } as never)).toBe(true);
  });

  it('where the browser can’t tell, each key at once', () => {
    vi.stubGlobal('IntersectionObserver', undefined);
    const shown = vi.fn();
    expect(onScreenTogether(shown)({} as HTMLElement, 'S1')).toBeUndefined();
    expect(shown).toHaveBeenCalledWith(['S1']);
  });
});

describe('onScreen', () => {
  it('runs once its element comes into view, then stops looking; at once where the browser can’t tell', () => {
    vi.stubGlobal('IntersectionObserver', FakeObserver);
    const shown = vi.fn();
    const action = onScreen(node, shown)!;
    const seen = FakeObserver.made[0];
    seen.see(false);
    expect(shown).not.toHaveBeenCalled();
    const later = vi.fn();
    action.update(later);
    seen.see();
    expect([shown.mock.calls.length, later.mock.calls.length, seen.disconnected]).toEqual([0, 1, true]);
    action.destroy();
    vi.stubGlobal('IntersectionObserver', undefined);
    const now = vi.fn();
    expect(onScreen(node, now)).toBeUndefined();
    expect(now).toHaveBeenCalledTimes(1);
  });
});
