import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import type { ProjectEntry } from '../../src/lib/load';
import {
  markRowsUpgraded,
  newTabRow,
  rowBadge,
  rowHomes,
  rowStep,
  rowsUpgraded,
  tabBadge,
  tabSections,
} from '../../src/lib/tab-rows';
import { summary } from './summary.helpers';

// The prefs are another module's (prefs.ts): a stand-in keeps them, as they are written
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
});

// A Projects row's badge (ATM-904, docs/ui-simplification-design.md §3.1): what waits on you in its project, whichever
// tab it shows: the tasks and reviews N need you counts, and the inbox's questions asked of you
describe('a Projects row’s badge (ATM-904)', () => {
  const waiting = (id: string, review: number, blocked: number, together: number, reviews: number, asked: number) =>
    ({
      id,
      name: id,
      path: `/work/${id}`,
      missing: false,
      summary: {
        ...summary({ needs_you: { review, blocked_on_user: blocked, together, code_reviews: reviews } }),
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
    expect(rowBadge(home, projects, true)).toBe(count);
  });

  it('with the Inbox off (ATM-964), its questions aren’t counted', () => {
    expect(rowBadge('a', projects, false)).toBe(10);
    expect(rowBadge('*', projects, false)).toBe(11);
  });

  it('none without a summary, or with no projects', () => {
    expect(rowBadge('a', [{ id: 'a', name: 'a', path: '', missing: false, summary: null }], true)).toBe(0);
    expect(rowBadge('*', [], true)).toBe(0);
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

describe('a row moved a place with ⌥↑ or ⌥↓ (ATM-904)', () => {
  const homes = ['a', 'b', 'c', '*'];

  it.each([
    ['b', -1, { before: 'a' }, 'up: before the one above'],
    ['c', -1, { before: 'b' }, 'the last one up'],
    ['a', 1, { before: 'c' }, 'down: before the one after the next'],
    ['b', 1, { before: null }, 'down to the last place: last'],
    ['a', -1, null, 'the first one up: nowhere'],
    ['c', 1, null, 'the last one down: nowhere (never past All Projects)'],
    ['*', -1, null, 'All Projects: keeps its place'],
    ['gone', 1, null, 'a row not there'],
  ] as const)('%s %i → %j (%s)', (home, step, to, why) => {
    expect(rowStep(homes, home, step), why).toEqual(to);
  });

  it('one project: nowhere to go', () => {
    expect(rowStep(['a'], 'a', 1)).toBeNull();
    expect(rowStep(['a'], 'a', -1)).toBeNull();
  });
});

// ATM-961 (docs/ui-simplification-design.md §3.3, §7)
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
