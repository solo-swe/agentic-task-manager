import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import type { ProjectEntry } from '../../src/lib/load';
import { DEFAULT_CHOICE } from '../../src/lib/needs-you-choice';
import {
  entryNumbers,
  markRowsUpgraded,
  newTabRow,
  numberedEntry,
  rowBadge,
  rowHomes,
  rowsUpgraded,
  shownSections,
  tabBadge,
  tabSections,
} from '../../src/lib/tab-rows';
import { summary } from './summary.helpers';

const prefs = vi.hoisted(() => ({ kept: {} as Record<string, unknown> }));
vi.mock('../../src/lib/prefs', () => ({
  getPref: (key: string, fallback: unknown) => (key in prefs.kept ? prefs.kept[key] : fallback),
  setPref: (key: string, value: unknown) => void (prefs.kept[key] = value),
}));
beforeEach(() => {
  prefs.kept = {};
});

const project = (id: string, codeReviews: number, inbox: number, waiting: string[] = []): ProjectEntry => ({
  id,
  name: id,
  path: `/work/${id}`,
  missing: false,
  summary: {
    ...summary({ needs_you: { review: 0, blocked_on_user: 0, together: 0, code_reviews: codeReviews } }),
    inbox: { open: inbox, questions: 0 },
    needs_you_reviews: waiting.map((reference) => ({ reference, title: reference, why: 'decision' })),
  } as unknown as ProjectEntry['summary'],
});

describe('a tab row’s badge (ATM-807)', () => {
  const projects = [project('a', 2, 3, ['CR-7']), project('b', 1, 0)];

  it.each([
    ['/projects/a/inbox', 3, 'the inbox’s items'],
    ['/projects/a/reviews', 2, 'the reviews waiting on you'],
    ['/projects/a/reviews/CR-7', 1, 'a review waiting on you'],
    ['/projects/a/reviews/CR-8', 0, 'a review not waiting on you'],
    ['/reviews', 3, 'All projects’ reviews: summed'],
    ['/projects/a/kanban', 0, 'a page with no badge'],
    ['/projects/b/inbox', 0, 'an empty inbox'],
    ['/projects/gone/inbox', 0, 'a project not listed'],
    ['/projects', 0, 'All projects’ Overview'],
    ['/new', 0, 'the new tab'],
  ])('%s: %i (%s)', (address, count) => {
    expect(tabBadge(address, projects)).toBe(count);
  });

  it('none without a summary', () => {
    expect(tabBadge('/projects/a/inbox', [{ id: 'a', name: 'a', path: '', missing: false, summary: null }])).toBe(0);
  });
});

describe('the sidebar’s sections (ATM-807, ATM-904)', () => {
  const tab = (id: string, pinned = false, home?: string): AppTab => ({
    id,
    address: `/${id}`,
    history: { entries: [], at: 0 },
    ...(pinned ? { pinned } : {}),
    ...(home === undefined ? {} : { home }),
  });

  it('the pinned tabs, then the open ones, each in order; none, one or many', () => {
    expect(tabSections([])).toEqual({ rows: [], pinned: [], open: [] });
    const [a, b, c] = [tab('a', true), tab('b'), tab('c', true)];
    expect(tabSections([a, b, c])).toEqual({ rows: [], pinned: [a, c], open: [b] });
  });

  it('the Projects rows first, in order, in neither of the others', () => {
    const [r1, r2, p, o] = [tab('r1', false, 'x'), tab('r2', false, '*'), tab('p', true), tab('o')];
    expect(tabSections([r1, r2, p, o])).toEqual({ rows: [r1, r2], pinned: [p], open: [o] });
  });

  const projectOf = (t: AppTab) => t.id.split('-')[0];
  const [p1, q1, p2] = [tab('p-1', true), tab('q-1', true), tab('p-2', true)];
  const [o1, o2, o3] = [tab('q-o1'), tab('p-o2'), tab('q-o3')];

  it.each([
    [{ pinned: 'titled', open: 'titled' }, [p1, q1, p2], [o1, o2, o3]],
    [{ pinned: 'grouped', open: 'titled' }, [p1, p2, q1], [o1, o2, o3]],
    [{ pinned: 'titled', open: 'grouped' }, [p1, q1, p2], [o1, o3, o2]],
  ] as const)('as shown, each section by its layout %j (ATM-1151)', (layouts, pinned, open) => {
    const row = tab('r', false, 'x');
    expect(shownSections([row, p1, o1, q1, o2, p2, o3], layouts, projectOf)).toEqual({ rows: [row], pinned, open });
  });
});

describe('the entry a number selects (ATM-1319)', () => {
  const tab = (id: string): AppTab => ({ id, address: `/${id}`, history: { entries: [], at: 0 } });
  const sections = (rows: number, pinned: number, open: number) => ({
    rows: Array.from({ length: rows }, (_, i) => tab(`r${i + 1}`)),
    pinned: Array.from({ length: pinned }, (_, i) => tab(`p${i + 1}`)),
    open: Array.from({ length: open }, (_, i) => tab(`o${i + 1}`)),
  });

  it.each([
    [sections(2, 1, 2), 1, 'r1', 'the first row'],
    [sections(2, 1, 2), 2, 'r2', 'the last row'],
    [sections(2, 1, 2), 3, 'p1', 'past the rows: the first pinned'],
    [sections(2, 1, 2), 4, 'o1', 'past the pinned: the first open'],
    [sections(2, 0, 2), 3, 'o1', 'no pinned: the open after the rows'],
    [sections(2, 1, 2), 9, 'o2', '9 the last of few'],
    [sections(3, 4, 5), 8, 'o1', '8 the eighth of many'],
    [sections(3, 4, 5), 9, 'o5', '9 the last of many, past the eighth'],
    [sections(2, 0, 0), 9, 'r2', '9 the last row when there are only rows'],
  ])('%#: entry %i is %s (%s)', (given, n, id) => {
    expect(numberedEntry(given, n)?.id).toBe(id);
  });

  it('none past the last, and none in an empty sidebar', () => {
    expect(numberedEntry(sections(2, 1, 0), 4)).toBeUndefined();
    expect(numberedEntry(sections(0, 0, 0), 1)).toBeUndefined();
    expect(numberedEntry(sections(0, 0, 0), 9)).toBeUndefined();
  });

  it.each<[ReturnType<typeof sections>, [string, number][], string]>([
    [sections(0, 0, 0), [], 'an empty sidebar: none'],
    [sections(1, 0, 0), [['r1', 1]], 'one entry: 1'],
    [
      sections(2, 1, 2),
      [
        ['r1', 1],
        ['r2', 2],
        ['p1', 3],
        ['o1', 4],
        ['o2', 5],
      ],
      'few: each its own, the last no 9',
    ],
    [
      sections(3, 3, 2),
      [
        ['r1', 1],
        ['r2', 2],
        ['r3', 3],
        ['p1', 4],
        ['p2', 5],
        ['p3', 6],
        ['o1', 7],
        ['o2', 8],
      ],
      'eight: the eighth keeps its 8',
    ],
    [
      sections(3, 4, 5),
      [
        ['r1', 1],
        ['r2', 2],
        ['r3', 3],
        ['p1', 4],
        ['p2', 5],
        ['p3', 6],
        ['p4', 7],
        ['o1', 8],
        ['o5', 9],
      ],
      'many: the first eight, and 9 on the last',
    ],
  ])('%#: the numbers shown', (given, numbers) => {
    expect([...entryNumbers(given)]).toEqual(numbers);
  });
});

describe('a Projects row’s badge (ATM-904)', () => {
  const waiting = (id: string, review: number, blocked: number, together: number, reviews: number, asked: number) =>
    ({
      id,
      name: id,
      path: `/work/${id}`,
      missing: false,
      summary: {
        ...summary({
          needs_you_tasks: (
            [
              ['review', review],
              ['blocked', blocked],
              ['together', together],
            ] as const
          ).flatMap(([reason, n]) =>
            Array.from({ length: n }, (_, i) => ({
              id: `${reason}-${i}`,
              name: reason,
              reason,
              in_active_sprint: true,
            })),
          ),
          needs_you_reviews: Array.from({ length: reviews }, (_, i) => ({
            id: `r${i}`,
            reference: `CR-${i}`,
            title: 'R',
            why: 'review' as const,
            in_active_sprint: true,
          })),
        }),
        inbox: { open: 9, questions: asked },
      },
    }) as unknown as ProjectEntry;
  const projects = [
    waiting('a', 1, 2, 3, 4, 5),
    waiting('b', 0, 0, 0, 1, 0),
    { ...waiting('c', 7, 0, 0, 0, 0), missing: true },
  ];

  it.each([
    [
      'a',
      15,
      'its tasks in review, blocked on you and to do together, its reviews and its questions; not its open items',
    ],
    ['b', 1, 'a review alone'],
    ['c', 0, 'a project whose folder is gone'],
    ['gone', 0, 'a project no longer listed'],
    ['*', 16, 'All Projects: every project’s'],
  ])('%s: %i (%s)', (home, count) => {
    expect(rowBadge(home, projects, true, DEFAULT_CHOICE)).toBe(count);
  });

  it('with the Inbox off (ATM-964), its questions aren’t counted', () => {
    expect(rowBadge('a', projects, false, DEFAULT_CHOICE)).toBe(10);
    expect(rowBadge('*', projects, false, DEFAULT_CHOICE)).toBe(11);
  });

  it('counts only the kinds Settings chose (ATM-1094); with the count off the rows, the questions alone', () => {
    const reviewsOnly = { ...DEFAULT_CHOICE, review: false, blocked: false, together: false };
    expect(rowBadge('a', projects, true, reviewsOnly)).toBe(9);
    expect(rowBadge('a', projects, true, null)).toBe(5);
    expect(rowBadge('*', projects, false, null)).toBe(0);
  });

  it('none without a summary, or with no projects', () => {
    expect(rowBadge('a', [{ id: 'a', name: 'a', path: '', missing: false, summary: null }], true, DEFAULT_CHOICE)).toBe(
      0,
    );
    expect(rowBadge('*', [], true, DEFAULT_CHOICE)).toBe(0);
  });
});

describe('the Projects rows of a workspace (ATM-904)', () => {
  const listed = (...ids: string[]) =>
    ids.map((id): ProjectEntry => ({ id, name: id, path: `/work/${id}`, missing: false, summary: null }));

  it.each([
    [[], [], 'none: no rows'],
    [['a'], ['a'], 'one project: no All Projects (CR-279)'],
    [['b', 'a'], ['b', 'a', '*'], 'two: in the workspace’s order, All Projects last'],
    [['c', 'a', 'b'], ['c', 'a', 'b', '*'], 'many'],
  ])('%j → %j (%s)', (ids, homes) => {
    expect(rowHomes(listed(...ids))).toEqual(homes);
  });

  it('a project whose folder is gone keeps its row, to remove it from there', () => {
    expect(rowHomes([{ ...listed('a')[0], missing: true }, ...listed('b')])).toEqual(['a', 'b', '*']);
  });
});

describe('New Tab gone', () => {
  it('an old link to it opens the first project’s row; with none, All Projects', () => {
    expect(newTabRow([project('b', 0, 0), project('a', 0, 0)])).toBe('b');
    expect(newTabRow([])).toBe('*');
  });

  it('each workspace’s tabs become its rows once: marked, not again; another workspace’s still to do', () => {
    expect(rowsUpgraded('default')).toBe(false);
    markRowsUpgraded('default');
    markRowsUpgraded('default');
    expect(prefs.kept.rowsUpgraded).toEqual(['default']);
    expect(rowsUpgraded('default')).toBe(true);
    expect(rowsUpgraded('work')).toBe(false);
    markRowsUpgraded('work');
    expect(prefs.kept.rowsUpgraded).toEqual(['default', 'work']);
  });

  it.each([{ default: true }, 'default', [3, null, 'work']])(
    'a malformed list (%j) reads as none, its other entries dropped when written',
    (kept) => {
      prefs.kept.rowsUpgraded = kept;
      expect(rowsUpgraded('default')).toBe(false);
      markRowsUpgraded('default');
      expect(prefs.kept.rowsUpgraded).toEqual(Array.isArray(kept) ? ['work', 'default'] : ['default']);
    },
  );
});
