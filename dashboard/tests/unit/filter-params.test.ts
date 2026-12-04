import { describe, expect, it } from 'vitest';
import {
  filterParamsOf,
  sameFilters,
  statusesAddress,
  withFilterParams,
  withoutFilterParams,
} from '../../src/lib/filter-params';
import { ACTIVE, BACKLOG, emptyFilters, FILTER_GROUPS, type Filters } from '../../src/lib/filters';
import { NO_SPRINTS } from '../../src/lib/sprints';
import { withView } from '../../src/lib/tabs';
import { sprintModel } from './views';

// The filters and the search in the address (lib/filter-params.ts, ATM-894)

const model = sprintModel({ sprints: [{ id: 'Phase 1' }, { id: 'Phase 2' }] } as never, []);
const filters = (given: Partial<Record<keyof Filters, string[]>>): Filters =>
  ({ ...emptyFilters(), ...Object.fromEntries(Object.entries(given).map(([g, v]) => [g, new Set(v)])) }) as Filters;
const plain = (f: Filters) => Object.fromEntries(FILTER_GROUPS.map((g) => [g, [...f[g]].sort()]));

describe('filterParamsOf and withFilterParams', () => {
  it('round-trip every group and the search: none, one, many values; one parameter per value', () => {
    const cases: Filters[] = [
      filters({}),
      filters({ sprint: [ACTIVE], status: ['blocked'] }),
      filters({
        sprint: ['Phase 1', BACKLOG],
        release: ['1.0'],
        component: ['api', 'ui'],
        type: ['feature'],
        status: ['todo', 'in_review'],
        priority: ['P0'],
        stage: ['coding'],
        label: ['ux', 'a,b'],
        agent: ['claude:x'],
      }),
    ];
    for (const f of cases) {
      const address = withFilterParams('/projects/p/kanban?task=T-1', f, 'log in');
      const back = filterParamsOf(address, model)!;
      expect(plain(back.filters)).toEqual(plain(f));
      expect(back.query).toBe('log in');
      expect(address).toContain('task=T-1');
    }
    expect(withFilterParams('/projects/p/list', filters({ label: ['a,b'] }), '')).toBe(
      '/projects/p/list?sprint=all&label=a,b',
    );
  });

  it('an address naming none: null, the tab’s own are kept', () => {
    expect(filterParamsOf('/projects/p/kanban', model)).toBeNull();
    expect(filterParamsOf('/projects/p/kanban?task=T-1&doc=a.md', model)).toBeNull();
  });

  it('naming one group: that one, the others empty; the search alone too', () => {
    const only = filterParamsOf('/projects/p/kanban?status=blocked', model)!;
    expect(plain(only.filters)).toEqual(plain(filters({ status: ['blocked'] })));
    expect(filterParamsOf('/projects/p/kanban?q=auth', model)!.query).toBe('auth');
  });

  it('sprint names are matched to the project’s sprints, unknown ones dropped; blank values dropped', () => {
    const f = filterParamsOf('/projects/p/kanban?sprint=phase%201&sprint=Gone&label=%20&label=ux', model)!.filters;
    expect([...f.sprint]).toEqual(['Phase 1']);
    expect([...f.label]).toEqual(['ux']);
  });

  it('a project without sprints: no Sprint parameter written', () => {
    expect(withFilterParams('/projects/p/kanban', filters({ sprint: [ACTIVE], type: ['bug'] }), '', false)).toBe(
      '/projects/p/kanban?type=bug',
    );
    expect(filterParamsOf('/projects/p/kanban?type=bug', NO_SPRINTS)!.filters.sprint.size).toBe(0);
  });
});

describe('the links and the other pages', () => {
  it('statusesAddress: those statuses, every sprint, nothing else', () => {
    expect(statusesAddress('/projects/p/kanban?q=x&type=bug', ['in_review', 'blocked'])).toBe(
      '/projects/p/kanban?sprint=all&status=in_review&status=blocked',
    );
  });

  it('withoutFilterParams: the filters and search gone, the rest kept; an address without them unchanged', () => {
    expect(withoutFilterParams('/projects/p/kanban?sprint=all&q=x&task=T-1')).toBe('/projects/p/kanban?task=T-1');
    expect(withoutFilterParams('/projects/p/kanban?task=T-1')).toBe('/projects/p/kanban?task=T-1');
  });

  it('a step to a view they don’t apply to leaves them behind; between the views they apply to they stay', () => {
    const board = '/projects/p/kanban?sprint=all&status=blocked&q=x';
    expect(withView(board, 'reviews')).toBe('/projects/p/reviews');
    expect(withView(board, 'list')).toBe('/projects/p/list?sprint=all&status=blocked&q=x');
  });

  it('sameFilters: the same values in any order and the same search', () => {
    const a = { filters: filters({ status: ['a', 'b'] }), query: 'x' };
    expect(sameFilters(a, { filters: filters({ status: ['b', 'a'] }), query: 'x' })).toBe(true);
    expect(sameFilters(a, { filters: filters({ status: ['a'] }), query: 'x' })).toBe(false);
    expect(sameFilters(a, { filters: filters({ status: ['a', 'b'] }), query: 'y' })).toBe(false);
  });
});
