import { describe, expect, it, vi } from 'vitest';
import {
  fitting,
  markTitle,
  MARK_STEP,
  neighbor,
  splitRow,
  Swipe,
  SWIPE_DISTANCE,
  SWIPE_PAUSE_MS,
  waitingIn,
} from '../../src/lib/workspaces/switcher';

// The sidebar's workspace switcher (lib/workspaces/switcher.ts, ATM-843). Reading a project list (load.ts) and what
// waits on the user in a project (projects.ts) are other modules': faked, recording what they were given
const fakes = vi.hoisted(() => ({ read: [] as unknown[] }));
vi.mock('../../src/lib/load', () => ({
  projectsFrom: (listed: unknown) => (fakes.read.push(listed), Array.isArray(listed) ? listed : []),
}));
vi.mock('../../src/lib/projects', () => ({ needsYou: (p: { waiting: number }) => p.waiting }));

const ws = (...ids: string[]) => ids.map((id) => ({ id }));
const ids = (list: { id: string }[]) => list.map((w) => w.id);

describe('which marks fit the row (ATM-843)', () => {
  it.each([
    // [workspaces, places in the row, marks shown]
    [1, 8, 1], // one and +
    [7, 8, 7], // every one and +
    [8, 8, 6], // + and ⋯ take two places
    [20, 8, 6],
    [3, 2, 1], // never fewer than the current one
    [3, 0, 1],
  ])('%i workspaces in %i places show %i', (count, places, shown) => {
    expect(fitting(count, places * MARK_STEP)).toBe(shown);
  });

  it('the first that fit, in order; the current one always among them, last when it would be in ⋯', () => {
    const all = ws('a', 'b', 'c', 'd');
    expect(splitRow(all, 'b', 4)).toEqual({ shown: all, more: [] });
    expect(ids(splitRow(all, 'b', 2).shown)).toEqual(['a', 'b']);
    expect(ids(splitRow(all, 'b', 2).more)).toEqual(['c', 'd']);
    const far = splitRow(all, 'd', 2);
    expect(ids(far.shown)).toEqual(['a', 'd']);
    expect(ids(far.more)).toEqual(['b', 'c']);
  });
});

describe('a workspace a step away', () => {
  it('the next or the one before, none past either end or for one not listed', () => {
    const list = ['default', 'work', 'home'];
    expect(neighbor(list, 'work', 1)).toBe('home');
    expect(neighbor(list, 'work', -1)).toBe('default');
    expect(neighbor(list, 'home', 1)).toBeNull();
    expect(neighbor(list, 'default', -1)).toBeNull();
    expect(neighbor(list, 'gone', 1)).toBeNull();
  });
});

describe('a two-finger swipe sideways', () => {
  it('switches once it goes far enough, once per swipe; a pause starts another', () => {
    const swipe = new Swipe();
    const step = SWIPE_DISTANCE / 4;
    expect([1, 2, 3].map((t) => swipe.push(step, 0, t))).toEqual([0, 0, 0]);
    expect(swipe.push(step, 0, 4)).toBe(1);
    // The rest of the same swipe does nothing
    expect(swipe.push(step * 4, 0, 5)).toBe(0);
    // After a pause, the other way
    const later = 5 + SWIPE_PAUSE_MS + 1;
    expect(swipe.push(-SWIPE_DISTANCE, 0, later)).toBe(-1);
  });

  it('scrolling up and down is no swipe, nor a sideways drift smaller than it', () => {
    const swipe = new Swipe();
    expect(swipe.push(0, 200, 1)).toBe(0);
    expect(swipe.push(SWIPE_DISTANCE, SWIPE_DISTANCE * 2, 2)).toBe(0);
    expect(swipe.push(SWIPE_DISTANCE - 1, 0, 3)).toBe(0);
  });
});

describe('what waits on the user in a workspace', () => {
  const answer = (body: unknown, ok = true) =>
    vi.fn(async () => ({ ok, json: async () => body }) as unknown as Response);

  it('its projects’ counts, all told, its list read as the page reads it; default’s from api/projects, another’s from its own', async () => {
    const projects = [{ waiting: 3 }, { waiting: 1 }, { waiting: 0 }];
    const fetchFn = answer({ projects });
    expect(await waitingIn('my work', fetchFn)).toBe(4);
    expect(fakes.read).toEqual([projects]);
    expect(fetchFn).toHaveBeenCalledWith('/api/v2/workspaces/my%20work/projects', { cache: 'no-store' });
    await waitingIn('default', fetchFn);
    expect(fetchFn).toHaveBeenLastCalledWith('/api/projects', { cache: 'no-store' });
  });

  it('none when the list can’t be read: an error, no answer, a failed request', async () => {
    expect(await waitingIn('work', answer({}, false))).toBe(0);
    expect(await waitingIn('work', answer(null))).toBe(0);
    expect(
      await waitingIn('work', async () => {
        throw new Error('offline');
      }),
    ).toBe(0);
  });

  it('a mark’s title: its name, and what waits there when anything does', () => {
    expect(markTitle('Work', 3)).toBe('Work: 3 waiting on you');
    expect(markTitle('Work', 0)).toBe('Work');
    expect(markTitle('Work', undefined)).toBe('Work');
  });
});
