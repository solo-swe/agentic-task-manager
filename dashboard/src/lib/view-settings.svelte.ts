import type { BurndownRange } from './burndown';
import {
  emptyFilters,
  FILTER_GROUPS,
  filtersFrom,
  sprintSelection as appliedSprintSelection,
  toggleFilter,
  type FilterGroup,
  type Filters,
  type ListSort,
} from './filters';
import type { ActivityRange } from './insights';
import type { ListGroupBy } from './list-groups';
import type { SprintModel } from './sprints';
import type { ViewId } from './tabs';
import type { ViewWindow } from './time-window';
import { defaultView, writeView, type SavedView } from './view-store';

/** How the project shown is looked at (ATM-1143, out of the dashboard's state): the filters, the search, and each
 * page's settings, saved per project and window tab (ATM-894, lib/view-store.ts). The sprints the filters are read
 * against and the tab shown are the dashboard's, given as functions. */
export class ViewSettings {
  readonly #sprints: () => SprintModel;
  readonly #tab: () => ViewId;

  constructor(sprints: () => SprintModel, tab: () => ViewId) {
    this.#sprints = sprints;
    this.#tab = tab;
  }

  filters = $state.raw<Filters>(emptyFilters());
  /** Keyword search over ID, name, description and type */
  query = $state('');
  /** The Sprint filter as it applies: "the active sprint" selects nothing while no sprint is active */
  get sprintSelection(): ReadonlySet<string> {
    return appliedSprintSelection(this.filters.sprint, this.#sprints());
  }
  /** Filters other than Sprint, or a search, narrow the board within its sprints (the scope bar says "filtered") */
  narrowed = $derived(
    this.query.trim() !== '' || FILTER_GROUPS.some((g) => g !== 'sprint' && this.filters[g].size > 0),
  );
  kanbanGroupBySprint = $state(false);
  kanbanShowSkipped = $state(false);
  /** The Kanban done column shows every card, not just the most recent */
  kanbanShowAllDone = $state(false);
  /** The List tab's order: as in the file, or by priority */
  listSort = $state<ListSort>('file');
  /** The List tab's groups, and whether its closed sprints are open */
  listGroupBy = $state<ListGroupBy>('sprint');
  listShowClosed = $state(false);
  /** The sprint the Progress tab focuses on (its ID, BACKLOG, or ACTIVE: the active one); null for all of them */
  progressSprint = $state<string | null>(defaultView().progressSprint);
  /** The filter panel's Sprint group lists the closed sprints too */
  filterClosedSprints = $state(false);
  /** The Progress tab's burndown range */
  progressRange = $state<BurndownRange>('sprint');
  /** Tasks outside the search and filters: left out of the graph, or grayed out in it */
  graphFiltered = $state<'hide' | 'dim'>('hide');
  /** The graph grays out done tasks, whatever the filters */
  graphDimDone = $state(false);
  /** The graph keeps the matching tasks fitted; panning or zooming turns it off */
  graphAutoFit = $state(true);
  /** What auto-fit keeps fitted, set by the fit buttons */
  graphFitTarget = $state<'all' | 'matches'>('matches');
  /** The graph's zoom and position once the user moved it; null while it is the automatic view */
  graphView = $state.raw<{ k: number; x: number; y: number } | null>(null);
  /** The Agents tab's zoomed time range; null shows everything */
  agentsWindow = $state.raw<ViewWindow | null>(null);
  /** The Agents timeline runs up to now and moves with time */
  agentsLive = $state(false);
  /** The period the Activity panel shows */
  activityRange = $state.raw<ActivityRange>({ preset: 'all' });
  /** Where this view is saved; null until the project's first load says which project this is */
  key = $state<string | null>(null);

  toggleFilter(group: FilterGroup, value: string) {
    // A Sprint pick replaces "the active sprint" kept while none is active: it isn't shown, so it isn't kept either
    const filters = group === 'sprint' ? { ...this.filters, sprint: this.sprintSelection } : this.filters;
    this.filters = toggleFilter(filters, group, value);
  }

  /** No filters and no search */
  clearFilters() {
    this.filters = emptyFilters();
    this.query = '';
  }

  /** The other filters and the search cleared, the sprints kept (the scope bar's "filtered ✕") */
  clearNarrowing() {
    this.filters = { ...emptyFilters(), sprint: this.filters.sprint };
    this.query = '';
  }

  /** The scope bar's choice: exactly these sprints (ACTIVE, a sprint's ID, BACKLOG), or none for all tasks */
  setSprintScope(values: string[]) {
    // A fresh set replaces the old one (filters is $state.raw): nothing mutates it
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    this.filters = { ...this.filters, sprint: new Set(values) };
  }

  /** The view as it is saved, with the tab shown */
  snapshot(): SavedView {
    return {
      filters: Object.fromEntries(FILTER_GROUPS.map((g) => [g, [...this.filters[g]]])) as SavedView['filters'],
      version: defaultView().version,
      query: this.query,
      tab: this.#tab(),
      kanban: {
        groupBySprint: this.kanbanGroupBySprint,
        showSkipped: this.kanbanShowSkipped,
        showAllDone: this.kanbanShowAllDone,
      },
      listSort: this.listSort,
      listGroupBy: this.listGroupBy,
      listShowClosed: this.listShowClosed,
      progressSprint: this.progressSprint,
      filterClosedSprints: this.filterClosedSprints,
      progressRange: this.progressRange,
      graphFiltered: this.graphFiltered,
      graphDimDone: this.graphDimDone,
      graphAutoFit: this.graphAutoFit,
      graphFitTarget: this.graphFitTarget,
      graph: this.graphView,
      agents: this.agentsWindow,
      agentsLive: this.agentsLive,
      activity: this.activityRange,
    };
  }

  /** Saved under its key, once it has one */
  save() {
    const view = this.snapshot(); // read first, so an $effect calling this tracks every field
    if (this.key) writeView(this.key, view);
  }

  /** A saved view's settings, its filters and search too; the tab is the address's, never the saved one (ATM-751) */
  apply(view: SavedView) {
    this.filters = filtersFrom(view.filters);
    this.query = view.query;
    this.kanbanGroupBySprint = view.kanban.groupBySprint;
    this.kanbanShowSkipped = view.kanban.showSkipped;
    this.kanbanShowAllDone = view.kanban.showAllDone;
    this.listSort = view.listSort;
    this.listGroupBy = view.listGroupBy;
    this.listShowClosed = view.listShowClosed;
    this.progressSprint = view.progressSprint;
    this.filterClosedSprints = view.filterClosedSprints;
    this.progressRange = view.progressRange;
    this.graphFiltered = view.graphFiltered;
    this.graphDimDone = view.graphDimDone;
    this.graphAutoFit = view.graphAutoFit;
    this.graphFitTarget = view.graphFitTarget;
    this.graphView = view.graph;
    this.agentsWindow = view.agents;
    this.agentsLive = view.agentsLive;
    this.activityRange = view.activity;
  }
}
