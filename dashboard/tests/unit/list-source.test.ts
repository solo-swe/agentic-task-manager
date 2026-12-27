import { describe, expect, it, vi } from 'vitest';
import type { KindCounts, TaskTallies } from '$generated/api';
import type { TaskPageAnswer } from '../../src/lib/load';
import { GroupPages, groupPagesKey, ListSource, SEARCH_PAUSE_MS } from '../../src/lib/tasks/list-source.svelte';
import type { Task } from '../../src/lib/types';

const kinds = (k: Partial<KindCounts> = {}): KindCounts => ({
  todo: 0,
  active: 0,
  review: 0,
  blocked: 0,
  done: 0,
  skipped: 0,
  ...k,
});
const task = (id: string) => ({ id, name: id }) as Task;

function routeOf(working: number, archived = 0) {
  const ids = (prefix: string, n: number) => Array.from({ length: n }, (_, i) => `${prefix}-${i + 1}`);
  const lists = { working: ids('T', working), archived: ids('A', archived) };
  const asked: string[] = [];
  const load = vi.fn(async (_project: string, query: string): Promise<TaskPageAnswer> => {
    asked.push(query);
    const q = new URLSearchParams(query);
    const list = q.get('archived') === 'true' ? lists.archived : lists.working;
    const offset = Number(q.get('offset'));
    const limit = Number(q.get('limit'));
    return {
      tasks: list.slice(offset, offset + limit).map(task),
      total: list.length,
      kinds: kinds({ todo: list.length }),
    };
  });
  return { load, asked };
}

const ids = (pages: GroupPages) => pages.tasks.map((t) => t.id);

describe('GroupPages', () => {
  it('starts with its first page, its total and its kinds; the next pages follow until none are left', async () => {
    const { load, asked } = routeOf(120);
    const pages = new GroupPages('p1', new URLSearchParams('label=ui'), false, load);
    expect([pages.total, pages.more]).toEqual([null, true]);
    await pages.start();
    expect(ids(pages)).toHaveLength(50);
    expect([pages.total, pages.kinds.todo, pages.more]).toEqual([120, 120, true]);
    expect(asked).toEqual(['label=ui&offset=0&limit=50']);
    await pages.next();
    await pages.next();
    expect(ids(pages)).toHaveLength(120);
    expect(ids(pages).at(-1)).toBe('T-120');
    expect(pages.more).toBe(false);
    await pages.next();
    expect(load).toHaveBeenCalledTimes(3);
  });

  it('with the archive, its first pages are both lists’; the archive’s tasks follow the working ones', async () => {
    const { load, asked } = routeOf(60, 30);
    const pages = new GroupPages('p1', new URLSearchParams(), true, load);
    await pages.start();
    expect(asked).toEqual(['offset=0&limit=50', 'offset=0&limit=50&archived=true']);
    expect([pages.total, pages.kinds.todo]).toEqual([90, 90]);
    expect(ids(pages)).toEqual([
      ...Array.from({ length: 50 }, (_, i) => `T-${i + 1}`),
      ...Array.from({ length: 30 }, (_, i) => `A-${i + 1}`),
    ]);
    await pages.next();
    expect(asked.at(-1)).toBe('offset=50&limit=50');
    expect(ids(pages)).toHaveLength(90);
    expect(ids(pages).slice(48, 52)).toEqual(['T-49', 'T-50', 'T-51', 'T-52']);
    expect(pages.more).toBe(false);
  });

  it('an empty group has nothing more; a refresh asks again for as much as was loaded', async () => {
    const empty = routeOf(0);
    const none = new GroupPages('p1', new URLSearchParams(), false, empty.load);
    await none.start();
    expect([ids(none), none.total, none.more]).toEqual([[], 0, false]);
    const { load, asked } = routeOf(80);
    const pages = new GroupPages('p1', new URLSearchParams(), false, load);
    await pages.start();
    await pages.next();
    await pages.refresh();
    expect(asked.at(-1)).toBe('offset=0&limit=80');
    expect(ids(pages)).toHaveLength(80);
  });

  it('a failure says why and keeps what was loaded; an answer to an earlier ask is dropped', async () => {
    const pending: { give: (a: TaskPageAnswer) => void; fail: (e: Error) => void }[] = [];
    const load = vi.fn(() => new Promise<TaskPageAnswer>((give, fail) => pending.push({ give, fail })));
    const pages = new GroupPages('p1', new URLSearchParams(), false, load);
    const first = pages.start();
    const again = pages.refresh();
    pending[1].give({ tasks: [task('new')], total: 1, kinds: kinds({ todo: 1 }) });
    await again;
    pending[0].give({ tasks: [task('old')], total: 1, kinds: kinds({ todo: 1 }) });
    await first;
    expect(ids(pages)).toEqual(['new']);
    const failing = pages.refresh();
    expect(pages.loading).toBe(true);
    pending[2].fail(new Error('HTTP 500'));
    await failing;
    expect([ids(pages), pages.failed, pages.loading]).toEqual([['new'], 'HTTP 500', false]);
  });
});

const tally = (matching: number) => ({ working: { facets: { matching } } }) as unknown as TaskTallies;

describe('ListSource', () => {
  it('asks the tally for the facets of the query; nothing for none', async () => {
    const loadTally = vi.fn(async () => tally(3));
    const source = new ListSource(loadTally, routeOf(3).load);
    await source.show(null, 1);
    expect(loadTally).not.toHaveBeenCalled();
    expect(source.pages({ by: 'none', key: 'all' })).toBeNull();
    const query = new URLSearchParams('status=todo');
    await source.show({ project: 'p1', query, withArchive: false }, 1);
    expect(loadTally).toHaveBeenCalledWith('p1', 'tasks', undefined, query);
    expect(source.facets).toEqual(tally(3));
  });

  it('each group’s pages are made once and asked after the render; a new query starts over; the same asks again only of new data', async () => {
    const { load, asked } = routeOf(3);
    const loadTally = vi.fn(async () => tally(3));
    const source = new ListSource(loadTally, load);
    const todo = () => ({ project: 'p1', query: new URLSearchParams('status=todo'), withArchive: false });
    await source.show(todo(), 1);
    const ui = source.pages({ by: 'label', key: 'ui' })!;
    expect(source.pages({ by: 'label', key: 'ui' })).toBe(ui);
    expect(asked).toEqual([]);
    await Promise.resolve();
    await vi.waitFor(() => expect(ids(ui)).toEqual(['T-1', 'T-2', 'T-3']));
    expect(asked).toEqual(['status=todo&label=ui&offset=0&limit=50']);
    await source.show(todo(), 1);
    expect([asked.length, loadTally.mock.calls.length]).toEqual([1, 1]);
    await source.show(todo(), 2);
    expect(source.pages({ by: 'label', key: 'ui' })).toBe(ui);
    expect([asked.length, loadTally.mock.calls.length]).toEqual([2, 2]);
    void source.show({ project: 'p1', query: new URLSearchParams('status=done'), withArchive: false }, 2);
    expect(source.facets).toBeNull();
    expect(source.pages({ by: 'label', key: 'ui' })).not.toBe(ui);
  });

  it('the groups wanted together are asked in one list request by their keys; one alone, or with the archive, of its own', async () => {
    const { load, asked } = routeOf(3);
    const answer = (n: number): TaskPageAnswer => ({ tasks: [task(`G-${n}`)], total: 1, kinds: kinds({ todo: 1 }) });
    const loadGroups = vi.fn(async () => new Map([['S1', answer(1)]]));
    const source = new ListSource(async () => tally(3), load, loadGroups);
    const shown = { project: 'p1', query: new URLSearchParams('status=todo'), withArchive: false };
    await source.show(shown, 1);
    const s1 = source.pages({ by: 'sprint', key: 'S1' })!;
    const s2 = source.pages({ by: 'sprint', key: 'S2' })!;
    expect(s1.loading).toBe(false);
    await Promise.resolve();
    expect(loadGroups).toHaveBeenCalledWith('p1', shown.query, 'sprint', ['S1', 'S2']);
    await vi.waitFor(() => expect(ids(s2)).toEqual(['T-1', 'T-2', 'T-3']));
    expect(ids(s1)).toEqual(['G-1']);
    expect(asked).toEqual(['status=todo&sprint=S2&offset=0&limit=50']);
    const s3 = source.pages({ by: 'sprint', key: 'S3' })!;
    await vi.waitFor(() => expect(ids(s3)).toHaveLength(3));
    expect(loadGroups).toHaveBeenCalledTimes(1);
    await source.show({ ...shown, withArchive: true }, 1);
    source.pages({ by: 'sprint', key: 'S1' });
    source.pages({ by: 'sprint', key: 'S2' });
    await Promise.resolve();
    expect(loadGroups).toHaveBeenCalledTimes(1);
  });

  it('a list request that fails has each group ask of its own, and a group asked since keeps its own answer', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const { load } = routeOf(2);
    const source = new ListSource(
      async () => tally(2),
      load,
      async () => Promise.reject(new Error('not found')),
    );
    await source.show({ project: 'p1', query: new URLSearchParams(), withArchive: false }, 1);
    const ui = source.pages({ by: 'label', key: 'ui' })!;
    const api = source.pages({ by: 'label', key: 'api' })!;
    await vi.waitFor(() =>
      expect([ids(ui), ids(api)]).toEqual([
        ['T-1', 'T-2'],
        ['T-1', 'T-2'],
      ]),
    );
    let give: (a: TaskPageAnswer | null) => void = () => {};
    const pages = new GroupPages('p1', new URLSearchParams(), false, load);
    const from = pages.startFrom(new Promise((resolve) => (give = resolve)));
    expect(pages.loading).toBe(true);
    await pages.refresh();
    give({ tasks: [task('old')], total: 1, kinds: kinds({ todo: 1 }) });
    await from;
    expect(ids(pages)).toEqual(['T-1', 'T-2']);
  });

  it('a query shown lately comes back as it was left, its facets and pages at once; asked again only of new data', async () => {
    const { load, asked } = routeOf(3);
    const source = new ListSource(async (project) => tally(project === 'p1' ? 1 : 2), load);
    const p1 = { project: 'p1', query: new URLSearchParams(), withArchive: false };
    await source.show(p1, 1);
    const pages = source.pages({ by: 'none', key: 'all' })!;
    await vi.waitFor(() => expect(ids(pages)).toHaveLength(3));
    await source.show({ project: 'p2', query: new URLSearchParams(), withArchive: false }, 1);
    expect(source.facets).toEqual(tally(2));
    await source.show(p1, 1);
    expect(source.facets).toEqual(tally(1));
    expect(source.pages({ by: 'none', key: 'all' })).toBe(pages);
    expect(asked).toHaveLength(1);
    await source.show({ project: 'p2', query: new URLSearchParams(), withArchive: false }, 1);
    const back = source.show(p1, 2);
    expect(source.facets).toEqual(tally(1));
    expect(source.pages({ by: 'none', key: 'all' })).toBe(pages);
    await back;
    await vi.waitFor(() => expect(asked).toHaveLength(2));
    expect(ids(pages)).toHaveLength(3);
  });

  it('made gives the pages made already and asks for none: nothing before a show or for a key not made', async () => {
    const { load, asked } = routeOf(3);
    const source = new ListSource(async () => tally(3), load);
    expect(source.made('label:ui')).toBeNull();
    await source.show({ project: 'p1', query: new URLSearchParams(), withArchive: false }, 1);
    expect(source.made(groupPagesKey({ by: 'label', key: 'ui' }))).toBeNull();
    await Promise.resolve();
    expect(asked).toEqual([]);
    const ui = source.pages({ by: 'label', key: 'ui' })!;
    expect(source.made(groupPagesKey({ by: 'label', key: 'ui' }))).toBe(ui);
  });

  it('a seed shows its facets and pages with nothing asked, and its pages go on by their own queries (ATM-1352)', async () => {
    const { load, asked } = routeOf(80);
    const loadTally = vi.fn(async () => tally(9));
    const source = new ListSource(loadTally, load);
    const shown = { project: 'p1', query: new URLSearchParams('sprint=S1'), withArchive: false };
    const column = new URLSearchParams('sprint=S1&status=todo&sort=ready_first');
    const first = { tasks: [task('T-1'), task('T-2')], total: 80, kinds: kinds({ todo: 80 }) };
    source.seed(shown, 4, tally(2), new Map([['board::todo', { query: column, answer: first }]]));
    await source.show(shown, 4);
    expect(source.facets).toEqual(tally(2));
    const todo = source.made('board::todo')!;
    expect([ids(todo), todo.total, todo.more]).toEqual([['T-1', 'T-2'], 80, true]);
    await Promise.resolve();
    expect([asked, loadTally.mock.calls]).toEqual([[], []]);
    await todo.next();
    expect(asked).toEqual(['sprint=S1&status=todo&sort=ready_first&offset=2&limit=50']);
  });

  it('a seed of the query shown fills its pages in place at the new data version, so the next show asks nothing', async () => {
    const { load, asked } = routeOf(3);
    const source = new ListSource(async () => tally(1), load);
    const shown = { project: 'p1', query: new URLSearchParams(), withArchive: false };
    await source.show(shown, 1);
    const all = source.pages({ by: 'none', key: 'all' })!;
    await vi.waitFor(() => expect(ids(all)).toHaveLength(3));
    const answer = { tasks: [task('T-9')], total: 1, kinds: kinds({ done: 1 }) };
    source.seed(
      shown,
      2,
      tally(5),
      new Map([[groupPagesKey({ by: 'none', key: 'all' }), { query: shown.query, answer }]]),
    );
    expect(source.made(groupPagesKey({ by: 'none', key: 'all' }))).toBe(all);
    expect([ids(all), source.facets]).toEqual([['T-9'], tally(5)]);
    await source.show(shown, 2);
    expect(asked).toHaveLength(1);
  });

  it('a search typed is asked once the keys pause, the last text alone; another change is asked at once (ATM-1359)', async () => {
    vi.useFakeTimers();
    try {
      const loadTally = vi.fn<(...asked: unknown[]) => Promise<ReturnType<typeof tally>>>(async () => tally(3));
      const asked = () => loadTally.mock.calls.map((c) => String(c[3]));
      const source = new ListSource(loadTally, routeOf(3).load);
      const shown = (query: string) => ({ project: 'p1', query: new URLSearchParams(query), withArchive: false });
      await source.show(shown('sprint=S1'), 1);
      loadTally.mockClear();
      const typed = ['s', 'si', 'sid'].map((text) => source.show(shown(`sprint=S1&search=${text}`), 1));
      await vi.advanceTimersByTimeAsync(SEARCH_PAUSE_MS - 1);
      expect(loadTally).not.toHaveBeenCalled();
      await vi.advanceTimersByTimeAsync(1);
      await Promise.all(typed);
      expect(asked()).toEqual(['sprint=S1&search=sid']);
      expect(source.query?.toString()).toBe('sprint=S1&search=sid');

      loadTally.mockClear();
      const backspaced = source.show(shown('sprint=S1&search=si'), 1);
      await source.show(shown('sprint=S1&search=sid'), 1);
      await vi.advanceTimersByTimeAsync(SEARCH_PAUSE_MS);
      await backspaced;
      expect(loadTally).not.toHaveBeenCalled();
      expect(source.query?.toString()).toBe('sprint=S1&search=sid');

      await source.show(shown('sprint=S2&search=sid'), 1);
      expect(asked()).toEqual(['sprint=S2&search=sid']);
    } finally {
      vi.useRealTimers();
    }
  });

  it('a failed tally is logged, the facets left as they were', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const source = new ListSource(async () => Promise.reject(new Error('HTTP 500')), routeOf(0).load);
    await source.show({ project: 'p1', query: new URLSearchParams(), withArchive: false }, 1);
    expect(source.facets).toBeNull();
    expect(error).toHaveBeenCalledWith('Loading the list’s counts failed:', expect.any(Error));
    error.mockRestore();
  });
});
