import { afterEach, describe, expect, it, vi } from 'vitest';
import type { GroupPages } from '../../src/lib/tasks/list-source.svelte';
import { loadMore, onScreen } from '../../src/lib/tasks/load-more';

// A paged list's next page as its end scrolls into view (lib/tasks/load-more.ts, ATM-1235, ATM-1236): the browser's
// IntersectionObserver is faked, an element a plain object
class FakeObserver {
  static made: FakeObserver[] = [];
  observed: unknown[] = [];
  disconnected = false;
  constructor(readonly callback: (entries: { isIntersecting: boolean }[]) => void) {
    FakeObserver.made.push(this);
  }
  observe(node: unknown) {
    this.observed.push(node);
  }
  disconnect() {
    this.disconnected = true;
  }
  /** The observed element comes into view, or not */
  see(isIntersecting = true) {
    this.callback([{ isIntersecting }]);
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
