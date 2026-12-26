import type { DashboardState } from '../state.svelte';
import { listQuery } from './list-query';

/** The List's query for what the page shows: its filters, search and sort, the sprints as `page` holds them now */
export function shownListQuery(page: DashboardState): URLSearchParams {
  return listQuery({
    filters: page.view.filters,
    model: page.sprints,
    search: page.view.query,
    meta: page.meta ?? undefined,
    sort: page.view.listSort,
    collection: page.collection,
  });
}
