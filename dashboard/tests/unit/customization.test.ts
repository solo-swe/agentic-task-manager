import { describe, expect, it } from 'vitest';
import {
  choiceOf,
  defaultCustomization,
  everything,
  isLastShown,
  moved,
  movedBefore,
  ownView,
  projectView,
  readCustomization,
  rowOf,
  shownOr,
  shownTabs,
  toggled,
  viewFor,
  withOwnView,
  withTabAdded,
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
  it('a new user’s: Kanban only, Overview only, no strip, no project’s own view, every tab listed in its order', () => {
    const c = defaultCustomization();
    expect(shownTabs(c.project_view)).toEqual(['kanban']);
    expect(shownTabs(c.all_projects_view)).toEqual(['projects']);
    expect(tabs(c.project_view)).toEqual(PROJECT_TABS);
    expect(tabs(c.all_projects_view)).toEqual(ALL_TABS);
    expect(c.timeline_strip).toBe(false);
    expect(c.project_views).toEqual({});
  });

  it('everything: every tab of every view, the strip', () => {
    const c = everything();
    expect(shownTabs(c.project_view)).toEqual(PROJECT_TABS);
    expect(shownTabs(c.all_projects_view)).toEqual(ALL_TABS);
    expect(c.timeline_strip).toBe(true);
    expect(c.project_views).toEqual({});
  });
});

describe('readCustomization', () => {
  it('what isn’t a customization is the defaults', () => {
    for (const value of [null, undefined, 'x', 3, [], {}])
      expect(readCustomization(value)).toEqual(defaultCustomization());
  });

  it('a saved one as it was', () => {
    const saved: Customization = {
      ...everything(),
      timeline_strip: false,
      project_views: {
        default: { atm: view([...PROJECT_TABS.map((t): [string, boolean] => [t, t === 'inbox'])]) as never },
      },
    };
    expect(readCustomization(JSON.parse(JSON.stringify(saved)))).toEqual(saved);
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

  it('a view showing nothing is its default; a project’s showing nothing, or not a view, uses the default one', () => {
    const read = readCustomization({
      project_view: [{ tab: 'kanban', shown: false }],
      all_projects_view: 'all',
      timeline_strip: 'yes',
      project_views: {
        default: { a: [{ tab: 'list', shown: false }], b: 'x', c: [{ tab: 'inbox', shown: true }] },
        w: 3,
      },
    });
    expect(read.project_view).toEqual(defaultCustomization().project_view);
    expect(read.all_projects_view).toEqual(defaultCustomization().all_projects_view);
    expect(read.timeline_strip).toBe(false);
    expect(Object.keys(read.project_views)).toEqual(['default']);
    expect(Object.keys(read.project_views.default)).toEqual(['c']);
    expect(shownTabs(read.project_views.default.c)).toEqual(['inbox']);
  });
});

describe('a project’s view', () => {
  const own = view<(typeof PROJECT_TABS)[number]>([
    ['inbox', true],
    ['kanban', false],
  ]);
  const c: Customization = { ...defaultCustomization(), project_views: { w: { p: own } } };

  it('its own when it has one, else the default project view; the choice that sets it the same', () => {
    expect(ownView(c, 'w', 'p')).toBe(own);
    expect(projectView(c, 'w', 'p')).toBe(own);
    expect(ownView(c, 'w', 'q')).toBeNull();
    expect(ownView(c, 'x', 'p')).toBeNull();
    expect(projectView(c, 'w', 'q')).toBe(c.project_view);
    expect(choiceOf(c, 'w', 'p')).toEqual({ kind: 'project', workspace: 'w', project: 'p' });
    expect(choiceOf(c, 'w', 'q')).toEqual({ kind: 'default' });
  });

  it('viewFor and withView name each view', () => {
    const next = view([['list', true]]);
    expect(viewFor(c, { kind: 'default' })).toBe(c.project_view);
    expect(viewFor(c, { kind: 'all' })).toBe(c.all_projects_view);
    expect(viewFor(c, { kind: 'project', workspace: 'w', project: 'p' })).toBe(own);
    expect(viewFor(c, { kind: 'project', workspace: 'w', project: 'q' })).toBe(c.project_view);
    expect(withView(c, { kind: 'default' }, next).project_view).toBe(next);
    expect(withView(c, { kind: 'all' }, next).all_projects_view).toBe(next);
    const projects = withView(c, { kind: 'project', workspace: 'w', project: 'q' }, next).project_views;
    expect(projects).toEqual({ w: { p: own, q: next } });
    expect(withView(c, { kind: 'project', workspace: 'v', project: 'q' }, next).project_views.v).toEqual({ q: next });
  });

  it('given its own view, it starts as a copy of the default one; one it has stays', () => {
    const fresh = withOwnView(c, 'w', 'q', true);
    expect(fresh.project_views.w.q).toEqual(c.project_view);
    expect(fresh.project_views.w.q).not.toBe(c.project_view);
    expect(withOwnView(c, 'w', 'p', true)).toBe(c);
  });

  it('back on the default one, its own is dropped, and its workspace with it when it was the last', () => {
    expect(withOwnView(c, 'w', 'p', false).project_views).toEqual({});
    const two = withOwnView(c, 'w', 'q', true);
    expect(Object.keys(withOwnView(two, 'w', 'p', false).project_views.w)).toEqual(['q']);
    expect(withOwnView(c, 'x', 'p', false).project_views).toEqual(c.project_views);
  });
});

describe('a view’s changes', () => {
  const v = view([
    ['a', true],
    ['b', false],
    ['c', true],
  ]);

  it('toggled shows or hides a tab, but never the last one shown', () => {
    expect(toggled(v, 'b', true)).toEqual(
      view([
        ['a', true],
        ['b', true],
        ['c', true],
      ]),
    );
    expect(toggled(v, 'a', false)).toEqual(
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
    expect(toggled(one, 'b', false)).toEqual(one);
    expect(isLastShown(one, 'b')).toBe(true);
    expect(isLastShown(one, 'a')).toBe(false);
    expect(isLastShown(v, 'a')).toBe(false);
  });

  it('moved by a step, kept within the view; an unknown tab moves nothing', () => {
    expect(tabs(moved(v, 'b', -1))).toEqual(['b', 'a', 'c']);
    expect(tabs(moved(v, 'b', 1))).toEqual(['a', 'c', 'b']);
    expect(tabs(moved(v, 'a', -1))).toEqual(['a', 'b', 'c']);
    expect(tabs(moved(v, 'c', 5))).toEqual(['a', 'b', 'c']);
    expect(tabs(moved(v, 'x' as never, 1))).toEqual(['a', 'b', 'c']);
  });

  it('dropped before another tab, or at the end; onto itself or unknown, nothing moves', () => {
    expect(tabs(movedBefore(v, 'c', 'a'))).toEqual(['c', 'a', 'b']);
    expect(tabs(movedBefore(v, 'a', 'c'))).toEqual(['b', 'a', 'c']);
    expect(tabs(movedBefore(v, 'a', null))).toEqual(['b', 'c', 'a']);
    expect(tabs(movedBefore(v, 'a', 'x' as never))).toEqual(['b', 'c', 'a']);
    expect(tabs(movedBefore(v, 'b', 'b'))).toEqual(['a', 'b', 'c']);
    expect(tabs(movedBefore(v, 'x' as never, 'a'))).toEqual(['a', 'b', 'c']);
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
  it('shows the tab after the tabs shown, in the default view or a project’s own', () => {
    const c = defaultCustomization();
    const added = withTabAdded(c, choiceOf(c, 'w', 'p'), 'inbox');
    expect(shownTabs(added.project_view)).toEqual(['kanban', 'inbox']);
    expect(tabs(added.project_view)).toHaveLength(PROJECT_TABS.length);
    const own = withOwnView(c, 'w', 'p', true);
    const ownAdded = withTabAdded(own, choiceOf(own, 'w', 'p'), 'reviews');
    expect(shownTabs(ownAdded.project_views.w.p)).toEqual(['kanban', 'reviews']);
    expect(ownAdded.project_view).toBe(own.project_view);
    expect(shownTabs(withTabAdded(c, { kind: 'all' }, 'board').all_projects_view)).toEqual(['projects', 'board']);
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
    expect(tabs(withTabAdded(c as Customization, { kind: 'all' }, 'board').all_projects_view)).toEqual([
      'projects',
      'list',
      'board',
    ]);
  });
});
