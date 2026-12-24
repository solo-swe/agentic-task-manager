import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { resetTurns, takeTurn, turnsWaiting } from '../../src/lib/render-turns';

function at(top: number, bottom = top + 100, connected = true): Element {
  return { isConnected: connected, getBoundingClientRect: () => ({ top, bottom }) } as unknown as Element;
}

const win = {
  innerHeight: 800,
  listeners: new Map<string, (() => void)[]>(),
  addEventListener(name: string, listener: () => void) {
    this.listeners.set(name, [...(this.listeners.get(name) ?? []), listener]);
  },
  fire(name: string) {
    for (const listener of this.listeners.get(name) ?? []) listener();
  },
};

function render(name: string, log: string[]) {
  let done: () => void = () => {};
  const fn = vi.fn(
    () =>
      new Promise<void>((resolve) => {
        log.push(name);
        done = resolve;
      }),
  );
  return { fn, finish: () => done() };
}

const drawn = async () => {
  for (let i = 0; i < 5; i++) await Promise.resolve();
};

let idle: (() => void)[] = [];
const runIdle = async () => {
  const waiting = idle;
  idle = [];
  waiting.forEach((act) => act());
  await Promise.resolve();
};

beforeEach(() => {
  resetTurns();
  idle = [];
  win.innerHeight = 800;
  vi.stubGlobal('window', win);
  vi.stubGlobal('requestIdleCallback', (act: () => void) => idle.push(act));
});

afterEach(() => vi.unstubAllGlobals());

describe('takeTurn', () => {
  it('one at a time, each when the page is idle after the one before has drawn', async () => {
    const log: string[] = [];
    const a = render('a', log);
    const b = render('b', log);
    takeTurn(() => at(0), a.fn);
    takeTurn(() => at(100), b.fn);
    expect(log).toEqual([]);
    await runIdle();
    expect(log).toEqual(['a']);
    expect(turnsWaiting()).toEqual({ waiting: 1, running: true });
    await runIdle();
    expect(log).toEqual(['a']);
    a.finish();
    await drawn();
    expect(idle).toHaveLength(1);
    await runIdle();
    expect(log).toEqual(['a', 'b']);
    b.finish();
    await drawn();
    expect(turnsWaiting()).toEqual({ waiting: 0, running: false });
  });

  it('the one nearest the view goes first: in it, then by distance, above or below; one not on the page last', async () => {
    const log: string[] = [];
    const first = render('first', log);
    takeTurn(() => at(0), first.fn);
    await runIdle();
    const turns = [
      ['far below', at(5000)],
      ['gone', undefined],
      ['just above', at(-300, -200)],
      ['in view', at(400)],
    ] as const;
    const made = turns.map(([name, el]) => {
      const r = render(name, log);
      takeTurn(() => el, r.fn);
      return r;
    });
    for (const r of [first, made[3], made[2], made[0]]) {
      r.finish();
      await drawn();
      expect(idle).toHaveLength(1);
      await runIdle();
    }
    expect(log).toEqual(['first', 'in view', 'just above', 'far below', 'gone']);
  });

  it('an element taken off the page counts as nowhere; a window of no height measures by the page’s', async () => {
    win.innerHeight = 0;
    vi.stubGlobal('document', { documentElement: { clientHeight: 800 } });
    const log: string[] = [];
    const first = render('first', log);
    takeTurn(() => at(0), first.fn);
    await runIdle();
    const removed = render('removed', log);
    const above = render('above', log);
    const below = render('just below', log);
    takeTurn(() => at(0, 100, false), removed.fn);
    takeTurn(() => at(-300, -200), above.fn);
    takeTurn(() => at(850), below.fn);
    for (const r of [first, below, above]) {
      r.finish();
      await drawn();
      expect(idle).toHaveLength(1);
      await runIdle();
    }
    expect(log).toEqual(['first', 'just below', 'above', 'removed']);
  });

  it('a turn canceled never runs; one whose render fails lets the next go', async () => {
    const log: string[] = [];
    const failing = vi.fn(() => {
      log.push('failing');
      return Promise.reject(new Error('no'));
    });
    const canceled = render('canceled', log);
    const next = render('next', log);
    takeTurn(() => at(0), failing);
    const cancel = takeTurn(() => at(0), canceled.fn);
    takeTurn(() => at(50), next.fn);
    cancel();
    await runIdle();
    await drawn();
    expect(idle).toHaveLength(1);
    await runIdle();
    expect(log).toEqual(['failing', 'next']);
  });

  it('a turn canceled after it was picked, before the page was idle, never runs; the next one goes', async () => {
    const log: string[] = [];
    const picked = render('picked', log);
    const next = render('next', log);
    const cancel = takeTurn(() => at(0), picked.fn);
    takeTurn(() => at(50), next.fn);
    expect(turnsWaiting()).toEqual({ waiting: 1, running: true });
    cancel();
    await runIdle();
    await drawn();
    expect(idle).toHaveLength(1);
    await runIdle();
    expect(log).toEqual(['next']);
    expect(picked.fn).not.toHaveBeenCalled();
  });

  it('while a mouse button is held (a drag picking lines), no turn starts; let go, they go on', async () => {
    const log: string[] = [];
    win.fire('mousedown');
    takeTurn(() => at(0), render('a', log).fn);
    expect(idle).toHaveLength(0);
    win.fire('mouseup');
    await runIdle();
    expect(log).toEqual(['a']);
    const b = render('b', log);
    resetTurns();
    takeTurn(() => at(0), b.fn);
    win.fire('mousedown');
    await runIdle();
    expect(log).toEqual(['a']);
    expect(turnsWaiting()).toEqual({ waiting: 1, running: false });
    win.fire('mouseup');
    await runIdle();
    expect(log).toEqual(['a', 'b']);
  });

  it('without an idle callback, a turn goes after a moment', async () => {
    vi.stubGlobal('requestIdleCallback', undefined);
    vi.useFakeTimers();
    try {
      const log: string[] = [];
      takeTurn(() => at(0), render('a', log).fn);
      expect(log).toEqual([]);
      vi.advanceTimersByTime(1);
      expect(log).toEqual(['a']);
    } finally {
      vi.useRealTimers();
    }
  });
});
