// The filters and the search in the address (ATM-894), as the Sprint filter was first (T-323, sprint-param.ts): each
// tab has its own, Back walks them, a link carries them. `?sprint=active&status=blocked&label=ux&q=login`: one
// parameter per value, as HTML forms send a list (a value may hold a comma); `q` the search. On a project's pages
// the filters apply to (tabs.ts SPRINT_VIEWS); a step to another page leaves them behind (tabs.ts withView).
import { addressParams, formatAddress } from './address';
import { emptyFilters, FILTER_GROUPS, type FilterGroup, type Filters } from './filters';
import { sprintParamOf, sprintParamValues } from './sprint-param';
import type { SprintModel } from './sprints';

/** The search's parameter */
export const QUERY_PARAM = 'q';
/** Every parameter the filters and the search use */
export const FILTER_PARAMS: readonly string[] = [...FILTER_GROUPS, QUERY_PARAM];

/** What an address names: the filters (every group, the ones it doesn't name empty) and the search */
export interface FilterParams {
  filters: Filters;
  query: string;
}

/** The filters and search `address` names; null when it names none (the tab's own are kept). A Sprint filter's
 * names are matched to the project's sprints (sprint-param.ts); the other groups' values are taken as given, to be
 * checked against the tasks by whoever applies them */
export function filterParamsOf(address: string, model: SprintModel): FilterParams | null {
  const params = addressParams(address);
  if (!FILTER_PARAMS.some((key) => params.has(key))) return null;
  const values = (group: FilterGroup) =>
    group === 'sprint'
      ? (sprintParamOf(address, model) ?? [])
      : params
          .getAll(group)
          .map((v) => v.trim())
          .filter(Boolean);
  // Fresh sets, never changed
  const filters = Object.fromEntries(FILTER_GROUPS.map((g) => [g, new Set(values(g))])) as unknown as Filters;
  return { filters, query: params.get(QUERY_PARAM) ?? '' };
}

/** `address` naming `filters` and `query`: the Sprint filter (all, when none) in a project with `sprints`, each other
 * group's values, the search when there is one; the other parameters kept */
export function withFilterParams(address: string, filters: Filters, query: string, sprints = true): string {
  const params = addressParams(address);
  for (const key of FILTER_PARAMS) params.delete(key);
  if (sprints) for (const value of sprintParamValues(filters.sprint)) params.append('sprint', value);
  for (const group of FILTER_GROUPS)
    if (group !== 'sprint') for (const value of filters[group]) params.append(group, value);
  if (query) params.set(QUERY_PARAM, query);
  return formatAddress(params);
}

/** `address` on the tasks in `statuses`, every sprint, no other filter or search: the Overview's status counts' and
 * the Progress popup's links (ATM-894: real addresses, so ⌘-click and Copy Link carry the filter) */
export function statusesAddress(address: string, statuses: readonly string[], sprints = true): string {
  return withFilterParams(address, { ...emptyFilters(), status: new Set(statuses) }, '', sprints);
}

/** `address` without filters or search: a page they don't apply to */
export function withoutFilterParams(address: string): string {
  const params = addressParams(address);
  if (!FILTER_PARAMS.some((key) => params.has(key))) return address;
  for (const key of FILTER_PARAMS) params.delete(key);
  return formatAddress(params);
}

/** Whether two sets of filters and searches are the same */
export function sameFilters(a: FilterParams, b: FilterParams): boolean {
  return (
    a.query === b.query &&
    FILTER_GROUPS.every(
      (g: FilterGroup) =>
        a.filters[g].size === b.filters[g].size && [...a.filters[g]].every((v) => b.filters[g].has(v)),
    )
  );
}
