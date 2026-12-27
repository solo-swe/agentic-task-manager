import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { compactAt, COMPACT_AFTER_PX, cutOff, holdScrolled, scrollBehavior, scrollToTask } from '../../src/lib/scroll';

describe('scrollBehavior (T-345)', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('smooth, but at once when the system asks to reduce motion, or nothing can tell', () => {
    const media = (reduce: boolean) => vi.fn((q: string) => ({ matches: reduce && q.includes('reduce') }));
    vi.stubGlobal('matchMedia', media(false));
    expect(scrollBehavior()).toBe('smooth');
    vi.stubGlobal('matchMedia', media(true));
    expect(scrollBehavior()).toBe('auto');
    vi.stubGlobal('matchMedia', undefined);
    expect(scrollBehavior()).toBe('smooth');
  });
});

describe('cutOff', () => {
  const items = [0, 110, 220, 330].map((offsetTop) => ({ offsetTop, offsetHeight: 100 }));

  it('counts nothing when everything is in view', () => {
    expect(cutOff(0, 500, items)).toEqual({ above: 0, below: 0 });
  });

  it('counts the items partly or fully below the bottom edge', () => {
    expect(cutOff(0, 250, items)).toEqual({ above: 0, below: 2 });
  });

  it('counts the items whose top is above the top edge', () => {
    expect(cutOff(150, 300, items)).toEqual({ above: 2, below: 0 });
  });

  it('counts both ways in the middle', () => {
    expect(cutOff(115, 200, items)).toEqual({ above: 2, below: 2 });
  });

  it('allows a pixel of rounding at either edge', () => {
    expect(cutOff(111, 320, items)).toEqual({ above: 1, below: 0 });
    expect(cutOff(108, 320, items)).toEqual({ above: 1, below: 1 });
  });
});

describe('scrollToTask', () => {
  const page = (cards: Record<string, unknown>) =>
    vi.stubGlobal('document', { getElementById: (id: string) => cards[id] ?? null });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('scrolls the card into view and highlights it for a moment', () => {
    vi.useFakeTimers();
    const card = { scrollIntoView: vi.fn(), style: { borderColor: '', boxShadow: '' } };
    page({ 'task-T-001': card });
    scrollToTask('T-001');
    expect(card.scrollIntoView).toHaveBeenCalledWith({ behavior: 'smooth', block: 'center' });
    expect(card.style.borderColor).toBe('var(--yellow)');
    expect(card.style.boxShadow).not.toBe('');
    vi.advanceTimersByTime(1999);
    expect(card.style.borderColor).toBe('var(--yellow)');
    vi.advanceTimersByTime(1);
    expect(card.style.borderColor).toBe('');
    expect(card.style.boxShadow).toBe('');
  });

  it('does nothing for a task without a card', () => {
    page({});
    expect(() => scrollToTask('T-404')).not.toThrow();
  });
});

describe('holdScrolled (ATM-1373)', () => {
  let frames: (() => void)[] = [];
  let now = 0;
  const frame = () => {
    const due = frames;
    frames = [];
    due.forEach((f) => f());
  };
  const scroller = () => {
    const listeners = new Map<string, () => void>();
    return {
      scrollTop: 0,
      isConnected: true,
      listeners,
      addEventListener: (name: string, fn: () => void) => listeners.set(name, fn),
      removeEventListener: (name: string) => listeners.delete(name),
    };
  };
  const hold = (el: ReturnType<typeof scroller>, top: number, ms?: number) =>
    holdScrolled(el as unknown as HTMLElement, top, ms);

  beforeEach(() => {
    frames = [];
    now = 0;
    vi.stubGlobal('requestAnimationFrame', (f: () => void) => frames.push(f));
    vi.stubGlobal('performance', { now: () => now });
  });
  afterEach(() => vi.unstubAllGlobals());

  it('scrolls there at once and back there while the content is drawn, until its time is up', () => {
    const el = scroller();
    hold(el, 400, 1000);
    expect(el.scrollTop).toBe(400);
    el.scrollTop = 120;
    frame();
    expect(el.scrollTop).toBe(400);
    now = 1001;
    el.scrollTop = 120;
    frame();
    expect(el.scrollTop).toBe(120);
    expect(frames).toHaveLength(0);
    expect(el.listeners.size).toBe(0);
  });

  it('lets go once the reader scrolls it themselves, whatever they use', () => {
    for (const input of ['wheel', 'touchstart', 'mousedown', 'keydown']) {
      const el = scroller();
      hold(el, 400);
      el.listeners.get(input)?.();
      el.scrollTop = 90;
      frame();
      expect(el.scrollTop, input).toBe(90);
      expect(el.listeners.size, input).toBe(0);
    }
  });

  it('lets go of a scroller no longer on the page, and holds nothing at the top', () => {
    const gone = scroller();
    hold(gone, 400);
    gone.isConnected = false;
    gone.scrollTop = 0;
    frame();
    expect(gone.scrollTop).toBe(0);
    expect(frames).toHaveLength(0);
    const top = scroller();
    hold(top, 0);
    expect(frames).toHaveLength(0);
    expect(top.listeners.size).toBe(0);
  });
});

describe('compactAt', () => {
  it('a full bar compacts once scrolled past the point, not at it', () => {
    expect(compactAt(0, false)).toBe(false);
    expect(compactAt(COMPACT_AFTER_PX, false)).toBe(false);
    expect(compactAt(COMPACT_AFTER_PX + 1, false)).toBe(true);
  });

  it('a compact bar grows back only at the top, so its own shrinking can’t undo it', () => {
    expect(compactAt(COMPACT_AFTER_PX + 1, true)).toBe(true);
    expect(compactAt(COMPACT_AFTER_PX, true)).toBe(true);
    expect(compactAt(1, true)).toBe(true);
    expect(compactAt(0, true)).toBe(false);
  });
});
