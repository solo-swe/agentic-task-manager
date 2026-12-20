// ATM-1143: the view's settings on their own. The filters' rules (filters.ts) and the storage (view-store.ts) are
// stubbed: what is checked is what the settings hand them and keep
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ACTIVE, emptyFilters, filtersFrom, type FilterGroup, type Filters } from '../../src/lib/filters';
import { NO_SPRINTS, type SprintModel } from '../../src/lib/sprints';
import type { ViewId } from '../../src/lib/tabs';
import { defaultView, type SavedView } from '../../src/lib/view-store';

const f = vi.hoisted(() => ({
  sprintSelection: vi.fn((selected: ReadonlySet<string>) => selected),
  toggleFilter: vi.fn(),
  writeView: vi.fn(),
}));
vi.mock('../../src/lib/filters', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../src/lib/filters')>()),
  sprintSelection: f.sprintSelection,
  toggleFilter: f.toggleFilter,
}));
vi.mock('../../src/lib/view-store', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../src/lib/view-store')>()),
  writeView: f.writeView,
}));

const { ViewSettings } = await import('../../src/lib/view-settings.svelte');

let sprints: SprintModel = NO_SPRINTS;
let tab: ViewId = 'kanban';
const settings = () =>
  new ViewSettings(
    () => sprints,
    () => tab,
  );
// A group left out is an empty one (filtersFrom makes an empty set of a missing list)
const filtering = (values: Partial<Record<FilterGroup, string[]>>): Filters =>
  filtersFrom(values as Record<FilterGroup, string[]>);

beforeEach(() => {
  sprints = NO_SPRINTS;
  tab = 'kanban';
  f.sprintSelection.mockReset().mockImplementation((selected) => selected);
  f.toggleFilter.mockReset();
  f.writeView.mockReset();
});

describe('ViewSettings', () => {
  it('starts with no filter, until a view is restored, the default view’s other settings, and nothing saved yet', () => {
    const v = settings();
    const { tab: defaultTab, ...defaults } = defaultView();
    const { tab: shown, ...view } = v.snapshot();
    expect(view).toEqual({ ...defaults, filters: { ...defaults.filters, sprint: [] } });
    expect(shown).toBe(defaultTab);
    expect(shown).toBe('kanban');
    expect(v.key).toBeNull();
    expect(v.narrowed).toBe(false);
  });

  it('the Sprint filter as it applies is the filters’ rule, on the sprints given', () => {
    const v = settings();
    v.filters = filtering({ sprint: [ACTIVE] });
    const model = { ...NO_SPRINTS };
    sprints = model;
    f.sprintSelection.mockReturnValue(new Set());
    expect(v.sprintSelection).toEqual(new Set());
    expect(f.sprintSelection).toHaveBeenCalledWith(v.filters.sprint, model);
  });

  it.each([
    ['a search', { query: 'login' }, true],
    ['blank search', { query: '  ' }, false],
    ['a status filter', { filters: filtering({ status: ['todo'] }) }, true],
    ['a Sprint filter alone', { filters: filtering({ sprint: [ACTIVE] }) }, false],
  ])('narrowed: %s → %s', (_, change, narrowed) => {
    const v = settings();
    Object.assign(v, change);
    expect(v.narrowed).toBe(narrowed);
  });

  it('a Sprint pick toggles from the selection as it applies; another group from the filters as they are', () => {
    const v = settings();
    v.filters = filtering({ sprint: [ACTIVE, 's1'], type: ['bug'] });
    const applied = new Set(['s1']);
    f.sprintSelection.mockReturnValue(applied);
    const toggled = filtering({ sprint: ['s1', 's2'] });
    f.toggleFilter.mockReturnValue(toggled);
    v.toggleFilter('sprint', 's2');
    expect(f.toggleFilter).toHaveBeenLastCalledWith(
      { ...filtering({ type: ['bug'] }), sprint: applied },
      'sprint',
      's2',
    );
    expect(v.filters).toBe(toggled);
    const before = v.filters;
    v.toggleFilter('type', 'bug');
    expect(f.toggleFilter).toHaveBeenLastCalledWith(before, 'type', 'bug');
  });

  it('clearFilters clears every filter and the search; clearNarrowing keeps the sprints', () => {
    const v = settings();
    v.filters = filtering({ sprint: ['s1'], status: ['todo'] });
    v.query = 'x';
    v.clearNarrowing();
    expect(v.filters).toEqual({ ...emptyFilters(), sprint: new Set(['s1']) });
    expect(v.query).toBe('');
    v.query = 'y';
    v.clearFilters();
    expect(v.filters).toEqual(emptyFilters());
    expect(v.query).toBe('');
  });

  it('setSprintScope replaces the Sprint filter only', () => {
    const v = settings();
    v.filters = filtering({ sprint: ['s1'], status: ['todo'] });
    v.setSprintScope([ACTIVE]);
    expect(v.filters).toEqual(filtering({ sprint: [ACTIVE], status: ['todo'] }));
    v.setSprintScope([]);
    expect(v.filters.sprint.size).toBe(0);
  });

  it('a saved view applied and snapshot again is the same view, with the tab shown, not the saved one', () => {
    const saved: SavedView = {
      ...defaultView(),
      filters: { ...defaultView().filters, status: ['todo'], sprint: ['s1'] },
      query: 'login',
      tab: 'graph',
      kanban: { groupBySprint: true, showSkipped: true, showAllDone: true },
      listSort: 'priority',
      listGroupBy: 'none',
      listShowClosed: true,
      progressSprint: 's1',
      filterClosedSprints: true,
      progressRange: 'all',
      graphFiltered: 'dim',
      graphDimDone: true,
      graphAutoFit: false,
      graphFitTarget: 'all',
      graph: { k: 2, x: 3, y: 4 },
      agents: { start: 1, end: 2, followEnd: false },
      agentsLive: true,
      activity: { preset: 'week' },
    };
    const v = settings();
    v.apply(saved);
    expect(v.snapshot()).toEqual({ ...saved, tab: 'kanban' });
  });

  it('save writes the snapshot under its key, and nothing without one', () => {
    const v = settings();
    v.save();
    expect(f.writeView).not.toHaveBeenCalled();
    v.key = 'k1';
    v.query = 'q';
    v.save();
    expect(f.writeView).toHaveBeenCalledWith('k1', v.snapshot());
  });
});
