import { describe, expect, it, vi } from 'vitest';
import type { KindCounts, SprintTally, TaskTallies, TaskTally } from '$generated/api';
import { ACTIVE, BACKLOG } from '../../src/lib/filters';
import type { SprintModel } from '../../src/lib/sprints';
import {
  archivedCountOf,
  facetCountsOf,
  matchingOf,
  firstCreated,
  headerCounts,
  leftoversOf,
  loadTally,
  notDoneOf,
  offeredValues,
  valueCounts,
  scopeCounts,
  sprintSize,
} from '../../src/lib/tally';

const kinds = (k: Partial<KindCounts> = {}): KindCounts => ({
  todo: 0,
  active: 0,
  review: 0,
  blocked: 0,
  done: 0,
  skipped: 0,
  ...k,
});
const sprint = (id: string | null, tasks: number, k: Partial<KindCounts>, open_in_closed = 0): SprintTally => ({
  sprint: id,
  tasks,
  open_in_closed,
  kinds: kinds(k),
});
const values = (v: Partial<TaskTally['values']> = {}): TaskTally['values'] => ({
  release: [],
  component: [],
  type: [],
  status: [],
  priority: [],
  label: [],
  agent: [],
  stage: [],
  ...v,
});
const use = (value: string, tasks = 1) => ({ value, tasks });
const none = { tasks: 0, values: [], none: 0 };
const facets: TaskTally['facets'] = {
  matching: 0,
  sprint: none,
  release: none,
  component: none,
  type: none,
  status: none,
  priority: none,
  stage: none,
  label: none,
  agent: none,
};
const tally: TaskTallies = {
  working: {
    tasks: 6,
    sprints: [
      sprint('Now', 3, { todo: 1, active: 1, done: 1 }),
      sprint('Old', 1, { todo: 1 }, 1),
      sprint(null, 2, { todo: 1, skipped: 1 }),
    ],
    values: values({ label: [use('ui', 3)], type: [use('feature', 6)], stage: [use('done')] }),
    first_created: '2026-03-01T00:00:00Z',
    problems: 2,
    resolutions: [
      { value: 'done', tasks: 1 },
      { value: 'wont_do', tasks: 1 },
    ],
    facets,
  },
  archived: {
    tasks: 2,
    sprints: [sprint('Old', 2, { done: 2 })],
    values: values({ label: [use('old'), use('ui')], type: [use('feature', 2)], stage: [use('merged', 2)] }),
    first_created: '2025-12-01T00:00:00Z',
    problems: 0,
    resolutions: [
      { value: 'done', tasks: 1 },
      { value: 'obsolete', tasks: 1 },
    ],
    facets,
  },
};
const model = { sprints: [{ id: 'Now', state: 'active' }] } as unknown as SprintModel;

describe('loadTally', () => {
  it('asks the tally route, not cached, the inbox’s with its collection', async () => {
    const fetchFn = vi.fn(async () => new Response(JSON.stringify(tally)));
    expect(await loadTally('p1', 'tasks', fetchFn)).toEqual(tally);
    expect(await loadTally('p1', 'inbox', fetchFn)).toEqual(tally);
    const asked = fetchFn.mock.calls.map((call: unknown[]) => [String(call[0]), call[1]]);
    expect(asked[0][0]).toMatch(/\/projects\/p1\/tally$/);
    expect(asked[1][0]).toMatch(/\/projects\/p1\/tally\?collection=inbox$/);
    expect(asked[0][1]).toEqual({ cache: 'no-store' });
    await loadTally('p1', 'tasks', fetchFn, new URLSearchParams('label=ui'));
    await loadTally('p1', 'inbox', fetchFn, new URLSearchParams('label=ui'));
    await loadTally('p1', 'tasks', fetchFn, new URLSearchParams());
    const more = fetchFn.mock.calls.slice(2).map((call: unknown[]) => String(call[0]));
    expect(more[0]).toMatch(/\/tally\?label=ui$/);
    expect(more[1]).toMatch(/\/tally\?collection=inbox&label=ui$/);
    expect(more[2]).toMatch(/\/tally$/);
  });

  it('a failed answer is an error', async () => {
    await expect(loadTally('p1', 'tasks', async () => new Response('', { status: 500 }))).rejects.toThrow('HTTP 500');
  });
});

describe('facetCountsOf and matchingOf (ATM-1235)', () => {
  const counted: TaskTallies = {
    ...tally,
    working: {
      ...tally.working,
      facets: {
        ...facets,
        matching: 4,
        sprint: { tasks: 5, values: [use('Now', 3), use('Old', 1)], none: 1 },
        label: { tasks: 4, values: [use('ui', 2)], none: 2 },
      },
    },
    archived: {
      ...tally.archived,
      facets: { ...facets, matching: 1, label: { tasks: 2, values: [use('ui'), use('old')], none: 0 } },
    },
  };

  it('each group’s tasks and its values’ counts; the sprint’s none as the backlog, the active one’s as ACTIVE too', () => {
    const counts = facetCountsOf(counted, false, model);
    expect(counts.label.all).toBe(4);
    expect([...counts.label.values]).toEqual([['ui', 2]]);
    expect(counts.sprint.all).toBe(5);
    expect(Object.fromEntries(counts.sprint.values)).toEqual({ Now: 3, [ACTIVE]: 3, Old: 1, [BACKLOG]: 1 });
    expect(counts.type.all).toBe(0);
  });

  it('the archive’s added with it; nothing before the tally comes', () => {
    const counts = facetCountsOf(counted, true, model);
    expect(counts.label.all).toBe(6);
    expect(Object.fromEntries(counts.label.values)).toEqual({ ui: 3, old: 1 });
    expect(matchingOf(counted, false)).toEqual({ matching: 4, of: 6 });
    expect(matchingOf(counted, true)).toEqual({ matching: 5, of: 8 });
    expect(matchingOf(null, true)).toEqual({ matching: 0, of: 0 });
    expect(facetCountsOf(null, true, model).sprint).toEqual({ all: 0, values: new Map() });
  });
});

describe('archivedCountOf (ATM-1270)', () => {
  const archiving = (n: number): TaskTallies => ({ ...tally, archived: { ...tally.archived, tasks: n } });

  it('the tasks’ meta.archived on the Tasks page, else their tally’s archive', () => {
    expect(archivedCountOf('kept', 'tasks', 5, archiving(2))).toBe(5);
    expect(archivedCountOf('kept', 'tasks', undefined, archiving(2))).toBe(2);
    expect(archivedCountOf('kept', 'tasks', 'many', archiving(0))).toBe(0);
    expect(archivedCountOf('kept', 'tasks', undefined, null)).toBe(0);
  });

  it('the inbox’s own items on the Inbox page, never the tasks’ meta.archived', () => {
    for (const [tasksArchived, itemsArchived] of [
      [0, 0],
      [5, 0],
      [0, 3],
      [5, 3],
    ]) {
      expect(archivedCountOf('kept', 'inbox', tasksArchived, archiving(itemsArchived))).toBe(itemsArchived);
    }
    expect(archivedCountOf('kept', 'inbox', 5, null)).toBe(0);
  });

  it('none where no archive is kept', () => {
    expect(archivedCountOf('not_needed', 'tasks', 5, archiving(2))).toBe(0);
    expect(archivedCountOf('not_needed', 'inbox', 5, archiving(2))).toBe(0);
  });
});

describe('firstCreated', () => {
  it('the working tasks’ first creation; with the archive, the earlier of both; none before the tally or a time', () => {
    expect(firstCreated(tally, false)).toBe(Date.parse('2026-03-01T00:00:00Z'));
    expect(firstCreated(tally, true)).toBe(Date.parse('2025-12-01T00:00:00Z'));
    expect(firstCreated(null, true)).toBeNull();
    const timeless = { ...tally, working: { ...tally.working, first_created: undefined } };
    expect(firstCreated(timeless, false)).toBeNull();
  });
});

describe('valueCounts and notDoneOf', () => {
  it('each value’s tasks, the archive’s added with it; none before the tally comes', () => {
    expect(valueCounts(tally, false, 'label')).toEqual(new Map([['ui', 3]]));
    expect(valueCounts(tally, true, 'label')).toEqual(
      new Map([
        ['ui', 4],
        ['old', 1],
      ]),
    );
    expect(valueCounts(null, true, 'type')).toEqual(new Map());
  });

  it('the finished tasks that weren’t done, by resolution, in the panel’s order, the archive’s added with it', () => {
    expect(notDoneOf(tally, false)).toEqual([{ resolution: 'wont_do', count: 1 }]);
    expect(notDoneOf(tally, true)).toEqual([
      { resolution: 'wont_do', count: 1 },
      { resolution: 'obsolete', count: 1 },
    ]);
    expect(notDoneOf(null, true)).toEqual([]);
  });
});

describe('offeredValues', () => {
  it('the working tasks’ values, the sprints holding tasks and the backlog for those in none', () => {
    expect(offeredValues(tally, false)).toEqual({
      ...values(),
      label: ['ui'],
      type: ['feature'],
      stage: ['done'],
      sprint: ['Now', 'Old', BACKLOG],
    });
  });

  it('with the archive, its values too, each once', () => {
    const offered = offeredValues(tally, true);
    expect(offered.label).toEqual(['ui', 'old']);
    expect(offered.type).toEqual(['feature']);
    expect(offered.stage).toEqual(['done', 'merged']);
    expect(offered.sprint).toEqual(['Now', 'Old', BACKLOG]);
  });

  it('nothing before the tally comes', () => {
    expect(offeredValues(null, true)).toEqual({ ...values(), sprint: [] });
  });
});

describe('the counts', () => {
  it('the header: the working tasks, the sprints holding some and the backlog', () => {
    expect(headerCounts(tally)).toEqual({ tasks: 6, sprints: 2, backlog: 2 });
    expect(headerCounts(null)).toEqual({ tasks: 0, sprints: 0, backlog: 0 });
  });

  it('a sprint’s size and the backlog’s, none for a sprint holding nothing', () => {
    expect(sprintSize(tally, 'Now')).toBe(3);
    expect(sprintSize(tally, null)).toBe(2);
    expect(sprintSize(tally, 'Gone')).toBe(0);
    expect(sprintSize(null, 'Now')).toBe(0);
  });

  it('the leftovers: open tasks in closed sprints, and those sprints', () => {
    expect(leftoversOf(tally)).toEqual({ count: 1, sprints: ['Old'] });
    expect(leftoversOf(null)).toEqual({ count: 0, sprints: [] });
  });

  it('a scope’s tasks by kind: every sprint’s without a selection, skipped ones left out of the total', () => {
    expect(scopeCounts(tally, model, new Set(), false)).toEqual({
      total: 5,
      todo: 3,
      active: 1,
      review: 0,
      blocked: 0,
      done: 1,
      skipped: 1,
    });
  });

  it('the selected sprints’ (the active one by ACTIVE, any case), the backlog’s, the archive’s with it', () => {
    expect(scopeCounts(tally, model, new Set([ACTIVE]), false)).toMatchObject({ total: 3, done: 1 });
    expect(scopeCounts(tally, model, new Set(['old']), false)).toMatchObject({ total: 1, todo: 1, done: 0 });
    expect(scopeCounts(tally, model, new Set(['Old']), true)).toMatchObject({ total: 3, todo: 1, done: 2 });
    expect(scopeCounts(tally, model, new Set([BACKLOG]), false)).toMatchObject({ total: 1, skipped: 1 });
    expect(scopeCounts(null, model, new Set(), true).total).toBe(0);
  });
});
