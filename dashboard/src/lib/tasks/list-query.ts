// The List's queries (ATM-1235): what the page's filters, search and sort ask atm's tasks route and its tally, so the
// List loads only what it shows, a page at a time, one query per group (Hakan's answer: each group paged like a board
// column). Pure: the list's source sends them.
import { ACTIVE, BACKLOG, FILTER_GROUPS, sprintSelection, type Filters, type ListSort } from '../filters';
import type { ListGroupBy } from '../list-groups';
import { activeSprint, type SprintModel } from '../sprints';

/** How many tasks a page of a group holds */
export const PAGE_SIZE = 50;

/** What the List asks for: the filters, the search and the sort as they apply */
export interface ListAsk {
  filters: Filters;
  model: SprintModel;
  search: string;
  /** The IDs of the tasks the search text names whole (a key typed whole): asked for by ID instead of searched */
  named?: readonly string[];
  sort: ListSort;
}

/**
 * The tasks route's query for the filters and the search (ATM-1234): each group's values repeated, the Sprint
 * filter's own values as atm takes them (the active sprint by its ID, the backlog as `backlog`); the sort as atm
 * names it (the file's order: none, atm's own)
 */
export function listQuery({ filters, model, search, named = [], sort }: ListAsk): URLSearchParams {
  const query = new URLSearchParams();
  for (const group of FILTER_GROUPS) {
    const values = group === 'sprint' ? sprintSelection(filters.sprint, model) : filters[group];
    for (const value of values) {
      if (group === 'sprint' && value === BACKLOG) query.set('backlog', 'true');
      else if (group === 'sprint' && value === ACTIVE) query.append('sprint', activeSprint(model)!.id);
      else query.append(group, value);
    }
  }
  if (named.length) for (const id of named) query.append('only', id);
  else if (search.trim()) query.set('search', search.trim());
  if (sort === 'priority') query.set('sort', 'priority');
  return query;
}

/** The group a list query names: `by` its value `key` (BACKLOG the backlog, list-groups' NO_VALUE none), `all` for
 * the whole list */
export interface ListGroupKey {
  by: ListGroupBy;
  key: string;
}

/** `query` narrowed to one group: its own value in place of the filter's for that group */
export function groupQuery(query: URLSearchParams, { by, key }: ListGroupKey): URLSearchParams {
  const narrowed = new URLSearchParams(query);
  if (by === 'none') return narrowed;
  if (by === 'sprint') {
    narrowed.delete('sprint');
    narrowed.delete('backlog');
    if (key === BACKLOG) narrowed.set('backlog', 'true');
    else narrowed.set('sprint', key);
    return narrowed;
  }
  narrowed.delete(by);
  narrowed.set(by, key);
  return narrowed;
}

/** `query`'s page from `offset`, `size` at most, of the archive's tasks with `archived` */
export function pageQuery(query: URLSearchParams, offset: number, archived: boolean, size = PAGE_SIZE): string {
  const paged = new URLSearchParams(query);
  paged.set('offset', String(offset));
  paged.set('limit', String(size));
  if (archived) paged.set('archived', 'true');
  return paged.toString();
}
