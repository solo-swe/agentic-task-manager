import {
  ACTIVE,
  BACKLOG,
  FILTER_GROUPS,
  sprintSelection,
  type FilterGroup,
  type Filters,
  type ListSort,
} from '../filters';
import type { ListGroupBy } from '../list-groups';
import type { Collection } from '../collections';
import { isUuid, ownKey, type KeyMeta } from '../keys';
import { activeSprint, type SprintModel } from '../sprints';

/** How many tasks a page of a group holds */
export const PAGE_SIZE = 50;

/** What the List asks for: the filters, the search and the sort as they apply */
export interface ListAsk {
  filters: Filters;
  model: SprintModel;
  search: string;
  /** The project's keys, which say whether the search text is a key typed whole */
  meta?: KeyMeta;
  sort: ListSort;
  /** The collection listed (ADR-019): the project's tasks, or its inbox's items (ATM-1240) */
  collection?: Collection;
}

/**
 * The tasks route's query for the filters and the search (ATM-1234): each group's values repeated, the Sprint
 * filter's own values as atm takes them (the active sprint by its ID, the backlog as `backlog`); a key or UUID typed
 * whole as the task it names (`only`, which atm resolves: ATM-1239), as the search can't find a key; the sort as atm
 * names it (the file's order: none, atm's own)
 */
export function listQuery({ filters, model, search, meta, sort, collection = 'tasks' }: ListAsk): URLSearchParams {
  const query = new URLSearchParams();
  if (collection !== 'tasks') query.set('collection', collection);
  for (const group of FILTER_GROUPS) {
    const values = group === 'sprint' ? sprintSelection(filters.sprint, model) : filters[group];
    for (const value of values) {
      if (group === 'sprint' && value === BACKLOG) query.set('backlog', 'true');
      else if (group === 'sprint' && value === ACTIVE) query.append('sprint', activeSprint(model)!.id);
      else query.append(group, value);
    }
  }
  const text = search.trim();
  if (text && (ownKey(text, meta) || isUuid(text))) query.set('only', text);
  else if (text) query.set('search', text);
  if (sort === 'priority') query.set('sort', 'priority');
  return query;
}

/** The kanban route's query for the filters and the search (ATM-1352): as `listQuery`, but the Sprint filter's values
 * as the address writes them (`:active`, `:backlog`), which atm resolves, so it needs no sprints first */
export function kanbanQuery({
  filters,
  search,
  meta,
}: {
  filters: Record<FilterGroup, Iterable<string>>;
  search: string;
  meta?: KeyMeta;
}): URLSearchParams {
  const query = new URLSearchParams();
  for (const group of FILTER_GROUPS) for (const value of filters[group]) query.append(group, value);
  const text = search.trim();
  if (text && (ownKey(text, meta) || isUuid(text))) query.set('only', text);
  else if (text) query.set('search', text);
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

/** `query` narrowed to the inbox's items waiting on you: their conversation has a question for you (ATM-1240) */
export function questionQuery(query: URLSearchParams): URLSearchParams {
  const narrowed = new URLSearchParams(query);
  narrowed.set('question_for_you', 'true');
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
