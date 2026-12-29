import type { ArchiveMode, FilterValues, SprintTally, TaskTallies } from '$generated/api';
import { browserFetch, tallyUrl, type Fetch } from './api/http';
import type { Collection } from './collections';
import { ACTIVE, BACKLOG, FILTER_GROUPS, type FacetCounts, type FilterGroup } from './filters';
import { byResolution } from './relations';
import type { ScopeCounts } from './scope';
import { activeSprint, type SprintModel } from './sprints';

/** atm's tally of `project`'s tasks (its inbox's items, with `collection` inbox), with the facets of the tasks route's
 * `filters` (ATM-1234: lib/tasks/list-query.ts) when given */
export async function loadTally(
  project: string,
  collection: Collection = 'tasks',
  fetchFn: Fetch = browserFetch,
  filters?: URLSearchParams,
): Promise<TaskTallies> {
  const url = tallyUrl(project, collection);
  const query = filters?.toString();
  const resp = await fetchFn(query ? `${url}${url.includes('?') ? '&' : '?'}${query}` : url, { cache: 'no-store' });
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return (await resp.json()) as TaskTallies;
}

/** How many of the page's list are archived (ATM-1270): none where no archive is kept (ATM-1216), whatever a project
 * moved to sidedb still has in its meta; for the tasks, `metaArchived` (meta.archived, written by atm archive), else the
 * archive as atm's tally counts it; for another collection (the inbox's items) its own tally's archive, as
 * meta.archived counts only the tasks */
export function archivedCountOf(
  mode: ArchiveMode,
  collection: Collection,
  metaArchived: unknown,
  tally: TaskTallies | null,
): number {
  if (mode === 'not_needed') return 0;
  if (collection === 'tasks' && typeof metaArchived === 'number') return metaArchived;
  return tally?.archived.tasks ?? 0;
}

/** When the project's first task was created, in ms: the working tasks', and the archive's too `withArchive`; none
 * before the tally comes, or without a creation time */
export function firstCreated(tally: TaskTallies | null, withArchive: boolean): number | null {
  const times = lists(tally, withArchive)
    .map((t) => Date.parse(t.first_created ?? ''))
    .filter((at) => !Number.isNaN(at));
  return times.length ? Math.min(...times) : null;
}

/** A filter group atm's tally counts the values of */
export type ValueGroup = keyof FilterValues;
const VALUE_GROUPS: readonly ValueGroup[] = [
  'release',
  'component',
  'type',
  'status',
  'priority',
  'label',
  'agent',
  'stage',
];

/** The values each filter group can choose; the Sprint group's are the sprints holding tasks, and BACKLOG when some
 * task is in none */
export type OfferedValues = Record<ValueGroup | 'sprint', string[]>;

const keyOf = (s: SprintTally) => s.sprint ?? BACKLOG;
const lists = (tally: TaskTallies | null, withArchive: boolean) =>
  tally ? (withArchive ? [tally.working, tally.archived] : [tally.working]) : [];

/** The values the working tasks have, and the archive's too `withArchive` (the page showing it); none before the tally
 * comes */
export function offeredValues(tally: TaskTallies | null, withArchive: boolean): OfferedValues {
  const tallies = lists(tally, withArchive);
  const offered = Object.fromEntries(
    VALUE_GROUPS.map((group) => [group, [...valueCounts(tally, withArchive, group).keys()]]),
  ) as Record<ValueGroup, string[]>;
  return { ...offered, sprint: [...new Set(tallies.flatMap((t) => t.sprints.map(keyOf)))] };
}

/** How many tasks have each value of `group` (ATM-1230: the project tab's counts): the working tasks', and the
 * archive's added `withArchive`; none before the tally comes */
export function valueCounts(tally: TaskTallies | null, withArchive: boolean, group: ValueGroup): Map<string, number> {
  const counts = new Map<string, number>();
  for (const t of lists(tally, withArchive))
    for (const use of t.values[group]) counts.set(use.value, (counts.get(use.value) ?? 0) + use.tasks);
  return counts;
}

/**
 * The Filters' counts (ATM-1235) from atm's facets of the filters on (`tally`, asked with them: lib/tasks/list-query.ts),
 * the archive's added `withArchive`: per group, the tasks the other groups keep (`all`) and each value's among them; the
 * sprint's tasks with none as BACKLOG, and the active sprint's as ACTIVE too. Empty before the tally comes.
 */
export function facetCountsOf(
  tally: TaskTallies | null,
  withArchive: boolean,
  model: SprintModel,
): Record<FilterGroup, FacetCounts> {
  const active = activeSprint(model)?.id;
  const counts = Object.fromEntries(
    FILTER_GROUPS.map((group) => [group, { all: 0, values: new Map<string, number>() }]),
  ) as Record<FilterGroup, { all: number; values: Map<string, number> }>;
  for (const t of lists(tally, withArchive))
    for (const group of FILTER_GROUPS) {
      const facet = t.facets[group];
      const own = counts[group];
      own.all += facet.tasks;
      const add = (value: string, n: number) => own.values.set(value, (own.values.get(value) ?? 0) + n);
      for (const use of facet.values) {
        add(use.value, use.tasks);
        if (group === 'sprint' && use.value === active) add(ACTIVE, use.tasks);
      }
      if (group === 'sprint' && facet.none) add(BACKLOG, facet.none);
    }
  return counts;
}

/** The tasks the filters on keep (ATM-1235: the Filters' "N of M tasks"), as atm's facets count them, and the list's
 * tasks; the archive's added `withArchive`. Both 0 before the tally comes */
export function matchingOf(tally: TaskTallies | null, withArchive: boolean): { matching: number; of: number } {
  const all = lists(tally, withArchive);
  return {
    matching: all.reduce((n, t) => n + t.facets.matching, 0),
    of: all.reduce((n, t) => n + t.tasks, 0),
  };
}

/** The finished tasks that weren't done, by how they ended (SR-2.8, ATM-1230: the progress widget's "Not done"), as
 * atm's tally counts them, the archive's added `withArchive`; in the page's order of resolutions */
export function notDoneOf(tally: TaskTallies | null, withArchive: boolean): { resolution: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const t of lists(tally, withArchive))
    for (const use of t.resolutions)
      if (use.value !== 'done') counts.set(use.value, (counts.get(use.value) ?? 0) + use.tasks);
  return byResolution(counts);
}

/** The header's counts: the working tasks, the sprints holding some, and those in no sprint */
export function headerCounts(tally: TaskTallies | null): { tasks: number; sprints: number; backlog: number } {
  const sprints = tally?.working.sprints ?? [];
  return {
    tasks: tally?.working.tasks ?? 0,
    sprints: sprints.filter((s) => s.sprint !== null).length,
    backlog: sprints.find((s) => s.sprint === null)?.tasks ?? 0,
  };
}

/** How many working tasks a sprint holds (`sprint` null: the backlog) */
export function sprintSize(tally: TaskTallies | null, sprint: string | null): number {
  return tally?.working.sprints.find((s) => s.sprint === sprint)?.tasks ?? 0;
}

/** The open tasks left in closed sprints (T-323): how many, and those sprints in the tally's order */
export function leftoversOf(tally: TaskTallies | null): { count: number; sprints: string[] } {
  const left = (tally?.working.sprints ?? []).filter((s) => s.open_in_closed > 0 && s.sprint !== null);
  return { count: left.reduce((n, s) => n + s.open_in_closed, 0), sprints: left.map((s) => s.sprint!) };
}

/** The tasks of the scope `selected` (the Sprint filter as it applies) by kind:
 * every sprint's without a selection; the archive's too `withArchive` */
export function scopeCounts(
  tally: TaskTallies | null,
  model: SprintModel,
  selected: ReadonlySet<string>,
  withArchive: boolean,
): ScopeCounts {
  const active = activeSprint(model)?.id;
  const ids = new Set([...selected].map((v) => (v === ACTIVE ? active : v)).map((v) => v?.toLowerCase()));
  const counts: ScopeCounts = { total: 0, done: 0, todo: 0, active: 0, review: 0, blocked: 0, skipped: 0 };
  for (const list of lists(tally, withArchive)) {
    for (const s of list.sprints) {
      if (selected.size && !ids.has(keyOf(s).toLowerCase())) continue;
      const k = s.kinds;
      counts.todo += k.todo;
      counts.active += k.active;
      counts.review += k.review;
      counts.blocked += k.blocked;
      counts.done += k.done;
      counts.skipped += k.skipped;
      counts.total += k.todo + k.active + k.review + k.blocked + k.done;
    }
  }
  return counts;
}
