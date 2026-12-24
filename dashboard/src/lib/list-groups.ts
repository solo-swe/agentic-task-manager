// The List tab's groups (T-323): by sprint, the planning view (the active sprint, the planned ones in order, the
// backlog, then the closed ones, most recent first), by label or by component, the way /atm-plan-sprint groups the
// backlog, or none.
import type { FilterFacets, TaskTallies } from '$generated/api';
import { componentLabel, componentOrder, type Component } from './components';
import { ACTIVE, BACKLOG } from './filters';
import type { Sprint, SprintModel } from './sprints';
import { labelOrder, labelText, type Vocabulary } from './vocab';

export type ListGroupBy = 'sprint' | 'label' | 'component' | 'none';
export const LIST_GROUP_BYS: readonly ListGroupBy[] = ['sprint', 'label', 'component', 'none'];

/** A group of the paged List (ATM-1235): its key as its query names it, its label, and how many tasks it holds */
export interface PagedGroup {
  /** A sprint's ID or BACKLOG, a label or a component, NO_VALUE (`:none`) for the tasks with none, 'all' ungrouped */
  key: string;
  label: string;
  count: number;
  /** Grouped by sprint: the sprint (none for the backlog) */
  sprint?: Sprint;
}

/** The value of the label and component groups that keeps the tasks with none (atm-lib's `NO_VALUE`) */
export const NO_VALUE = ':none';

/**
 * The paged List's groups (ATM-1235), from atm's facets of the filters on (`facets`, the working tasks' and, with
 * Include archived, the archive's): each value the group's facet counts among the tasks the other filters keep, and
 * its tasks with none; a group the filters narrow lists only the values selected (`selected`: the filter as it
 * applies, the backlog BACKLOG). By sprint: the active one, the planned ones in order, the backlog, then the closed
 * ones, most recent first; by label or component in the project's order, the tasks with none last.
 */
export function pagedGroups(
  facets: readonly FilterFacets[],
  by: ListGroupBy,
  selected: ReadonlySet<string>,
  model: SprintModel,
  vocab: Vocabulary,
  projectComponents: readonly Component[] = [],
): PagedGroup[] {
  if (by === 'none') return [{ key: 'all', label: 'All', count: sum(facets.map((f) => f.matching)) }];
  const counts = new Map<string, number>();
  for (const f of facets) {
    const facet = f[by];
    for (const { value, tasks } of facet.values) counts.set(value, (counts.get(value) ?? 0) + tasks);
    if (facet.none) {
      const none = by === 'sprint' ? BACKLOG : NO_VALUE;
      counts.set(none, (counts.get(none) ?? 0) + facet.none);
    }
  }
  const kept = (key: string) => (counts.get(key) ?? 0) > 0 && (selected.size === 0 || selected.has(key));
  if (by === 'sprint') {
    const state = (s: Sprint['state']) => model.sprints.filter((x) => x.state === s);
    return [...state('active'), ...state('planned'), undefined, ...state('closed').reverse()]
      .map((sprint) => {
        const key = sprint?.id ?? BACKLOG;
        return { key, label: sprint?.id ?? 'Backlog', count: counts.get(key) ?? 0, sprint };
      })
      .filter((g) => kept(g.key));
  }
  const order = by === 'label' ? labelOrder(vocab) : componentOrder(projectComponents);
  const named = (key: string) =>
    by === 'label'
      ? key === NO_VALUE
        ? 'No label'
        : labelText(vocab, key)
      : key === NO_VALUE
        ? 'No component'
        : componentLabel(projectComponents, key);
  return [...counts.keys()]
    .filter(kept)
    .sort((a, b) => (a === NO_VALUE ? 1 : b === NO_VALUE ? -1 : order(a, b)))
    .map((key) => ({ key, label: named(key), count: counts.get(key)! }));
}

const sum = (counts: readonly number[]) => counts.reduce((n, c) => n + c, 0);

/** The facets a paged view reads (ATM-1235): the working tasks', and the archive's too `withArchive`; none before the
 * tally comes */
export function shownFacets(tally: TaskTallies | null, withArchive: boolean): FilterFacets[] {
  if (!tally) return [];
  return withArchive ? [tally.working.facets, tally.archived.facets] : [tally.working.facets];
}

/** Whether the tasks the filters keep are in more than one sprint (the backlog, BACKLOG, one of them), among the
 * sprints `selected` (the Sprint filter as it applies; all, when empty): cards name their sprint then, where the view
 * doesn't group by sprint */
export function severalSprints(facets: readonly FilterFacets[], selected: ReadonlySet<string> = new Set()): boolean {
  const sprints = new Set<string>();
  for (const f of facets) {
    for (const v of f.sprint.values) if (v.tasks > 0) sprints.add(v.value);
    if (f.sprint.none > 0) sprints.add(BACKLOG);
  }
  const shown = selected.size ? [...sprints].filter((s) => selected.has(s)) : [...sprints];
  return shown.length > 1;
}

/** The Sprint filter as it applies, `selection` (filters.ts's `sprintSelection`), with the active sprint by its ID */
export function sprintsSelected(selection: ReadonlySet<string>, model: SprintModel): ReadonlySet<string> {
  const active = model.sprints.find((s) => s.state === 'active')?.id;
  return new Set([...selection].map((v) => (v === ACTIVE && active ? active : v)));
}
