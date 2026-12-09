import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectEntry } from '../../src/lib/load';
import { inRoot, reactive } from './runes.svelte';

// The All projects search (lib/overview/board-search.svelte.ts, T-261, ATM-752): asked once per pause in typing, and
// again when the cards change. The server's search (load.ts), the cards each project shows (allboard.ts) and the
// dashboard's query and scope (state.svelte.ts, a reactive fake) are other modules': faked, recording what they were
// asked. An integration test only for Svelte's runtime: its effect runs on the client's build of Svelte, which jsdom's
// project compiles to (in Node, modules are compiled for the server, where effects never run)
const fakes = vi.hoisted(() => ({
  searches: [] as string[],
  answer: (() => Promise.resolve({ found: true })) as (query: string) => Promise<unknown>,
  dashboard: null as unknown as { boardQuery: string; boardScope: string },
}));
vi.mock('../../src/lib/load', () => ({
  searchProjects: (query: string) => (fakes.searches.push(query), fakes.answer(query)),
}));
vi.mock('../../src/lib/allboard', () => ({
  BOARD_COLUMNS: [{ id: 'todo' }],
  boardOf: (p: ProjectEntry & { cards?: string[] }, scope: string) =>
    p.cards ? { todo: { cards: p.cards.map((id) => ({ id: `${scope}:${id}` })) } } : null,
}));
vi.mock('../../src/lib/state.svelte', () => ({
  get dashboard() {
    return fakes.dashboard;
  },
}));

const { boardSearch, SEARCH_PAUSE_MS } = await import('../../src/lib/overview/board-search.svelte');

const project = (id: string, cards?: string[]) => ({ id, cards }) as unknown as ProjectEntry;
let projects = reactive({ list: [project('a', ['T-1'])] });
let stop: () => void = () => {};

function search() {
  const root = inRoot(() => boardSearch(() => projects.list));
  stop = root.stop;
  flushSync();
  return root.made;
}
const type = (query: string) => {
  fakes.dashboard.boardQuery = query;
  flushSync();
};

beforeEach(() => {
  vi.useFakeTimers();
  fakes.searches = [];
  fakes.answer = () => Promise.resolve({ found: true });
  fakes.dashboard = reactive({ boardQuery: '', boardScope: 'active' });
  projects = reactive({ list: [project('a', ['T-1'])] });
});
afterEach(() => {
  stop();
  vi.useRealTimers();
});

describe('boardSearch', () => {
  it('nothing searched: no match, nothing asked', () => {
    const s = search();
    vi.advanceTimersByTime(SEARCH_PAUSE_MS);
    expect([s.match, fakes.searches]).toEqual([null, []]);
  });

  it('asked once typing pauses, the words trimmed; the answer is the match', async () => {
    const s = search();
    type('  log');
    vi.advanceTimersByTime(SEARCH_PAUSE_MS - 1);
    type('  login ');
    vi.advanceTimersByTime(SEARCH_PAUSE_MS - 1);
    expect(fakes.searches).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(fakes.searches).toEqual(['login']);
    await vi.runAllTimersAsync();
    expect(s.match).toEqual({ found: true });
  });

  it('asked again when the cards change, not when they stay; an answer overtaken by a newer ask is dropped', async () => {
    const answers: ((v: unknown) => void)[] = [];
    fakes.answer = () => new Promise((resolve) => answers.push(resolve));
    const s = search();
    type('x');
    vi.advanceTimersByTime(SEARCH_PAUSE_MS);
    // The same cards: not asked again
    projects.list = [project('a', ['T-1'])];
    flushSync();
    vi.advanceTimersByTime(SEARCH_PAUSE_MS);
    expect(fakes.searches).toEqual(['x']);
    // Another card, or the scope: asked again; the first answer, coming late, is dropped
    projects.list = [project('a', ['T-1', 'T-2'])];
    flushSync();
    answers[0]({ old: true });
    await Promise.resolve();
    expect(s.match).toBeNull();
    fakes.dashboard.boardScope = 'all';
    flushSync();
    vi.advanceTimersByTime(SEARCH_PAUSE_MS);
    expect(fakes.searches).toEqual(['x', 'x']);
    answers[1]({ fresh: true });
    await vi.runAllTimersAsync();
    expect(s.match).toEqual({ fresh: true });
  });

  it('cleared: no match again; a failed search is logged', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    const s = search();
    type('x');
    vi.advanceTimersByTime(SEARCH_PAUSE_MS);
    await vi.runAllTimersAsync();
    expect(s.match).toEqual({ found: true });
    type('');
    expect(s.match).toBeNull();
    fakes.answer = () => Promise.reject(new Error('offline'));
    type('y');
    vi.advanceTimersByTime(SEARCH_PAUSE_MS);
    await vi.runAllTimersAsync();
    expect(logged).toHaveBeenCalledWith('Searching the projects failed:', expect.any(Error));
    logged.mockRestore();
  });
});
