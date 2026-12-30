import { describe, expect, it } from 'vitest';
import { ALL_ITEMS, itemOf, ITEMS, OVERVIEW_TABS } from '../../src/lib/address';
import { withProject } from '../../src/lib/routes';
import {
  adjacent,
  ALL_ITEM_VIEWS,
  DEFAULT_VIEW,
  itemOfOverviewTab,
  itemOfView,
  namesView,
  OVERVIEW_ICONS,
  OVERVIEW_LABELS,
  PROJECT_ITEM_VIEWS,
  reviewsHome,
  tabEntry,
  VIEW_ICONS,
  VIEW_LABELS,
  viewOf,
  VIEWS,
  withView,
} from '../../src/lib/tabs';

describe('a tab’s name and icon', () => {
  it('a project’s tab: its view’s', () => {
    expect(tabEntry('project', 'graph')).toEqual({ id: 'graph', label: 'Dependencies', icon: 'network' });
    for (const view of VIEWS)
      expect(tabEntry('project', view)).toEqual({ id: view, label: VIEW_LABELS[view], icon: VIEW_ICONS[view] });
  });

  it('All Projects’ tabs: the project view each is, every project’s at once; the board is the Omniboard', () => {
    expect(tabEntry('all', 'projects')).toEqual({ id: 'projects', label: 'Overview', icon: 'layout-dashboard' });
    expect(tabEntry('all', 'board')).toEqual({ id: 'board', label: 'Omniboard', icon: 'square-kanban' });
    for (const tab of OVERVIEW_TABS) {
      expect(OVERVIEW_LABELS[tab], tab).toBeTruthy();
      expect(OVERVIEW_ICONS[tab], tab).toBeTruthy();
    }
  });
});

describe('viewOf', () => {
  it("reads the project's tab from its address (T-429)", () => {
    expect(viewOf('/projects/p1/kanban')).toBe('kanban');
    expect(viewOf('/projects/p1/progress?about')).toBe('progress');
    expect(viewOf('/?view=list')).toBe('list');
    expect(namesView('/projects/p1/list')).toBe(true);
    expect(namesView('/projects/p1')).toBe(false);
  });

  it('falls back to the first tab, the Kanban (ATM-902: no longer the Overview, ATM-751)', () => {
    expect(DEFAULT_VIEW).toBe('kanban');
    expect(viewOf('')).toBe('kanban');
    expect(viewOf('/')).toBe('kanban');
    expect(viewOf('/projects/p1')).toBe('kanban');
    expect(viewOf('/projects/p1/nope')).toBe('kanban');
    expect(viewOf('/projects/p1/graph')).toBe('graph');
  });
});

describe('withView', () => {
  it('sets the view and keeps other parameters', () => {
    expect(withView('/projects/p1', 'kanban')).toBe('/projects/p1/kanban');
    expect(withView('/projects/p1/graph', 'progress')).toBe('/projects/p1/progress');
    expect(withView('/projects/p1?about', 'kanban')).toBe('/projects/p1/kanban?about');
  });

  it('round-trips through viewOf', () => {
    for (const v of VIEWS) expect(viewOf(withView('/projects/p1?x=y', v))).toBe(v);
  });

  it('from a review’s or a task’s page, the view’s page: the item left behind (found trying the app, ATM-1411)', () => {
    expect(withView('/projects/p1/reviews/CR-2', 'kanban')).toBe('/projects/p1/kanban');
    expect(withView('/projects/p1/reviews/CR-2/diffs?round=2&file=a.rs', 'kanban')).toBe('/projects/p1/kanban');
    expect(withView('/projects/p1/tasks/T-1', 'list')).toBe('/projects/p1/list');
    expect(withView('/projects/p1/documents/docs/x.md', 'graph')).toBe('/projects/p1/graph');
  });
});

describe('reviewsHome (ATM-1261)', () => {
  const review = '/projects/p1/reviews?review=CR-7&section=diffs';

  it('the project’s Reviews list while its view shows Reviews', () => {
    expect(reviewsHome(review, ['kanban', 'reviews'])).toBe('/projects/p1/reviews');
  });

  it('else its first shown tab, with nothing of the review kept; the default view with none', () => {
    expect(reviewsHome(review, ['list', 'kanban'])).toBe('/projects/p1/list');
    expect(reviewsHome(review, ['not-a-tab', 'graph'])).toBe('/projects/p1/graph');
    expect(reviewsHome(review, [])).toBe(`/projects/p1/${DEFAULT_VIEW}`);
  });
});

describe('adjacent', () => {
  it('moves left/right and wraps; from a value not in the list, from the first', () => {
    const items = ['a', 'b', 'c'];
    expect(adjacent(items, 'a', 1)).toBe('b');
    expect(adjacent(items, 'c', 1)).toBe('a');
    expect(adjacent(items, 'a', -1)).toBe('c');
    expect(adjacent(items, 'x', 1)).toBe('b');
  });
});

describe('the items’ views', () => {
  it('a project’s views are its items’ in order; each view is in exactly one item', () => {
    expect(ITEMS.flatMap((item) => PROJECT_ITEM_VIEWS[item])).toEqual([...VIEWS]);
    expect(PROJECT_ITEM_VIEWS.tasks).toEqual(['kanban', 'list', 'graph']);
    expect(PROJECT_ITEM_VIEWS.timeline).toEqual(['timeline']);
    expect(PROJECT_ITEM_VIEWS.analysis).toEqual(['progress', 'agents']);
    for (const view of VIEWS) expect(PROJECT_ITEM_VIEWS[itemOfView(view)]).toContain(view);
  });

  it('All projects has five items, Tasks with the Board and the List; every overview tab is in one', () => {
    expect(Object.keys(ALL_ITEM_VIEWS)).toEqual(ALL_ITEMS);
    expect(ALL_ITEM_VIEWS.tasks).toEqual(['board', 'list']);
    expect(ALL_ITEM_VIEWS.timeline).toEqual(['timeline']);
    expect(ALL_ITEM_VIEWS.analysis).toEqual(['progress', 'agents']);
    expect(OVERVIEW_TABS.map(itemOfOverviewTab)).toEqual([
      'overview',
      'tasks',
      'tasks',
      'analysis',
      'analysis',
      'timeline',
      'reviews',
    ]);
  });

  it('a view’s item is the one address.ts gives its address', () => {
    for (const view of VIEWS) expect(itemOf(`/projects/p1/${view}`)).toBe(itemOfView(view));
    for (const tab of OVERVIEW_TABS) expect(itemOf(withProject('/', null, tab))).toBe(itemOfOverviewTab(tab));
  });
});
