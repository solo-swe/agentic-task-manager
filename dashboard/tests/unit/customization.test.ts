import { describe, expect, it } from 'vitest';
import {
  addTab,
  defaultCustomization,
  everything,
  isLastShown,
  move,
  moveBefore,
  readCustomization,
  rowOf,
  shownOr,
  shownTabs,
  toggle,
  viewFor,
  withView,
  type Customization,
  type ViewTab,
} from '../../src/lib/customization';
import { ALL_TABS, PROJECT_TABS } from '../../src/lib/tabs';

// The user's customization (lib/customization.ts, ATM-903): read as atm reads it, and the changes Settings makes

const view = <T extends string>(entries: [T, boolean][]): ViewTab<T>[] =>
  entries.map(([tab, shown]) => ({ tab, shown }));
const tabs = (v: readonly ViewTab[]) => v.map((t) => t.tab);

describe('the defaults and Show everything', () => {
  it('a new user’s: Kanban only, Overview only, no strip, every tab listed in its order', () => {
    const c = defaultCustomization();
    expect(shownTabs(c.project_view)).toEqual(['kanban']);
    expect(shownTabs(c.all_projects_view)).toEqual(['projects']);
    expect(tabs(c.project_view)).toEqual(PROJECT_TABS);
    expect(tabs(c.all_projects_view)).toEqual(ALL_TABS);
    expect(c.timeline_strip).toBe(false);
  });

  it('everything: every tab of both views, the strip', () => {
    const c = everything();
    expect(shownTabs(c.project_view)).toEqual(PROJECT_TABS);
    expect(shownTabs(c.all_projects_view)).toEqual(ALL_TABS);
    expect(c.timeline_strip).toBe(true);
  });
});

describe('readCustomization', () => {
  it('what isn’t a customization is the defaults', () => {
    for (const value of [null, undefined, 'x', 3, [], {}])
      expect(readCustomization(value)).toEqual(defaultCustomization());
  });

  it('a saved one as it was; a field it doesn’t have (an earlier build’s project views) left out', () => {
    const saved: Customization = { ...everything(), timeline_strip: false };
    expect(readCustomization(JSON.parse(JSON.stringify(saved)))).toEqual(saved);
    expect(readCustomization({ ...saved, project_views: { default: {} } })).toEqual(saved);
  });

  it('an unknown tab (a newer atm’s, or one gone) left out, one missing added hidden at the end, a repeat ignored', () => {
    const read = readCustomization({
      project_view: [
        { tab: 'list', shown: true },
        { tab: 'roadmap', shown: true },
        { tab: 'list', shown: false },
        { tab: 'kanban', shown: false },
        { tab: 'graph' },
        'inbox',
      ],
    });
    expect(read.project_view.slice(0, 2)).toEqual(
      view([
        ['list', true],
        ['kanban', false],
      ]),
    );
    expect(tabs(read.project_view)).toEqual([
      'list',
      'kanban',
      ...PROJECT_TABS.filter((t) => t !== 'list' && t !== 'kanban'),
    ]);
    expect(shownTabs(read.project_view)).toEqual(['list']);
  });

  it('a view showing nothing, or not a view, is its default; a strip that isn’t a boolean is off', () => {
    const read = readCustomization({
      project_view: [{ tab: 'kanban', shown: false }],
      all_projects_view: 'all',
      timeline_strip: 'yes',
    });
    expect(read).toEqual(defaultCustomization());
  });
});

describe('a page’s view', () => {
  it('viewFor and withView name each page’s', () => {
    const c = defaultCustomization();
    const next = view([['list', true]]);
    expect(viewFor(c, 'project')).toBe(c.project_view);
    expect(viewFor(c, 'all')).toBe(c.all_projects_view);
    expect(withView(c, 'project', next).project_view).toBe(next);
    expect(withView(c, 'all', next).all_projects_view).toBe(next);
  });
});

describe('a view’s changes', () => {
  const v = view([
    ['a', true],
    ['b', false],
    ['c', true],
  ]);

  it('toggle shows or hides a tab, but never the last one shown', () => {
    expect(toggle(v, 'b', true)).toEqual(
      view([
        ['a', true],
        ['b', true],
        ['c', true],
      ]),
    );
    expect(toggle(v, 'a', false)).toEqual(
      view([
        ['a', false],
        ['b', false],
        ['c', true],
      ]),
    );
    const one = view([
      ['a', false],
      ['b', true],
    ]);
    expect(toggle(one, 'b', false)).toEqual(one);
    expect(isLastShown(one, 'b')).toBe(true);
    expect(isLastShown(one, 'a')).toBe(false);
    expect(isLastShown(v, 'a')).toBe(false);
  });

  it('move by a step, kept within the view; an unknown tab moves nothing', () => {
    expect(tabs(move(v, 'b', -1))).toEqual(['b', 'a', 'c']);
    expect(tabs(move(v, 'b', 1))).toEqual(['a', 'c', 'b']);
    expect(tabs(move(v, 'a', -1))).toEqual(['a', 'b', 'c']);
    expect(tabs(move(v, 'c', 5))).toEqual(['a', 'b', 'c']);
    expect(tabs(move(v, 'x' as never, 1))).toEqual(['a', 'b', 'c']);
  });

  it('moveBefore another tab, or to the end; onto itself or unknown, nothing moves', () => {
    expect(tabs(moveBefore(v, 'c', 'a'))).toEqual(['c', 'a', 'b']);
    expect(tabs(moveBefore(v, 'a', 'c'))).toEqual(['b', 'a', 'c']);
    expect(tabs(moveBefore(v, 'a', null))).toEqual(['b', 'c', 'a']);
    expect(tabs(moveBefore(v, 'a', 'x' as never))).toEqual(['b', 'c', 'a']);
    expect(tabs(moveBefore(v, 'b', 'b'))).toEqual(['a', 'b', 'c']);
    expect(tabs(moveBefore(v, 'x' as never, 'a'))).toEqual(['a', 'b', 'c']);
  });

  it('shownOr: the tab when shown, else the first shown', () => {
    expect(shownOr(v, 'c')).toBe('c');
    expect(shownOr(v, 'b')).toBe('a');
    expect(shownOr(v, null)).toBe('a');
    expect(shownOr(view([['a', false]]), null)).toBe('a');
  });

  it('a page’s row: the tabs shown, then the current one when hidden, visiting', () => {
    expect(rowOf(v, 'c')).toEqual({ tabs: ['a', 'c'], visiting: null });
    expect(rowOf(v, 'b')).toEqual({ tabs: ['a', 'c', 'b'], visiting: 'b' });
  });
});

describe('Add to my tabs', () => {
  it('shows the tab after the tabs shown, in the project view or All Projects’', () => {
    const c = defaultCustomization();
    const next = addTab(c, 'project', 'inbox');
    expect(shownTabs(next.project_view)).toEqual(['kanban', 'inbox']);
    expect(tabs(next.project_view)).toHaveLength(PROJECT_TABS.length);
    expect(next.all_projects_view).toBe(c.all_projects_view);
    expect(shownTabs(addTab(c, 'all', 'board').all_projects_view)).toEqual(['projects', 'board']);
  });

  it('after the last tab shown, wherever it is', () => {
    const c = {
      ...defaultCustomization(),
      all_projects_view: view([
        ['board', false],
        ['projects', false],
        ['list', true],
      ]),
    };
    expect(tabs(addTab(c as Customization, 'all', 'board').all_projects_view)).toEqual(['projects', 'list', 'board']);
  });
});
