<script lang="ts">
  // A project's page: its views as one flat row of tabs (ATM-902, docs/ui-simplification-design.md §2), Kanban, Task
  // List, Dependencies, …, with no items above them; the panel of the one shown under them. The tabs are those the
  // user's project view shows, in their order (ATM-903, §5.1); a link to another shows it last, visiting (§2.3)
  import { tabEntry, type ViewId } from '../tabs';
  import { availableView, featureOn, rowOf, tabFeature } from '../customization';
  import { customization, keepTab as keep } from '../customization.svelte';
  import { inboxBadge, inboxQuestions, reviewsWaiting } from '../projects';
  import { dashboard } from '../state.svelte';
  import { clashSource } from '../clash-source.svelte';
  import { graphSource } from '../graph/graph-source.svelte';
  import { listQuery } from '../tasks/list-query';
  import { listSource } from '../tasks/list-source.svelte';
  import AgentsTab from '../agents/AgentsTab.svelte';
  import DepGraph from '../graph/DepGraph.svelte';
  import KanbanBoard from '../kanban/KanbanBoard.svelte';
  import ProgressTab from '../progress/ProgressTab.svelte';
  import ProjectTab from './ProjectTab.svelte';
  import ReviewsTab from './ReviewsTab.svelte';
  import DocumentsPage from '../documents-page/DocumentsPage.svelte';
  import InboxView from '../inbox/InboxView.svelte';
  import ScopeBar from './ScopeBar.svelte';
  import ViewTabs from './ViewTabs.svelte';
  import TaskGrid from '../tasks/TaskGrid.svelte';
  import TimelinePage from '../timeline/TimelinePage.svelte';

  const view = $derived(dashboard.tab);
  // The tabs of features turned off are left out (ATM-964); a link to one still visits it
  const row = $derived(rowOf(availableView(customization.value, 'project', customization.value.project_view), view));
  const tabs = $derived(row.tabs.map((id) => tabEntry('project', id)));
  const keepTab = (tab: ViewId) => keep('project', tab);
  /** The project's code reviews waiting on the user (ATM-606), from its summary: the Code Reviews item's badge */
  const reviewsForYou = $derived(reviewsWaiting(dashboard.projects.find((p) => p.id === dashboard.projectId)));
  const shownProject = $derived(dashboard.projects.find((p) => p.id === dashboard.projectId));
  const badges: Partial<Record<ViewId, { count: number; says: string; id: string }>> = $derived({
    // The Inbox: its items waiting, and the questions waiting on you (ATM-812, docs/inbox-replies-design.md §4)
    inbox: {
      count: inboxBadge(shownProject),
      says: inboxQuestions(shownProject)
        ? `waiting in the inbox, ${inboxQuestions(shownProject)} a question for you`
        : 'waiting in the inbox',
      id: 'inbox-waiting',
    },
    reviews: {
      count: reviewsForYou,
      says: 'waiting for you: a decision, a round, or an answer to read',
      id: 'reviews-waiting',
    },
  });

  // The address is the source of truth (FR-2.2): selecting a tab writes it, back/forward and links read it
  // (state.svelte.ts onNavigate)
  const selectView = (next: ViewId) => next !== view && dashboard.selectTab(next);

  // The project's clashes for the cards and the details (ATM-1233), asked again with each change atm tells of
  $effect(() => {
    void dashboard.loadedAt;
    if (dashboard.loaded) void clashSource.show(dashboard.projectId);
  });
  // The project's graph asked ahead of its tab's first visit, once the page is idle (ATM-1238): the tab draws it
  // without waiting on atm, and asks for it again while shown; never for a project whose view has no Dependencies tab
  $effect(() => {
    const project = dashboard.projectId;
    if (!dashboard.loaded || !project || !row.tabs.includes('graph')) return;
    const ask = () => void graphSource.ahead(project);
    if (typeof requestIdleCallback !== 'function') return void setTimeout(ask, 0);
    const idle = requestIdleCallback(ask, { timeout: 1000 });
    return () => cancelIdleCallback(idle);
  });
  // The List's facets and pages (ATM-1235), which the Filters' counts read too: the filters on, asked again with each
  // change atm tells of
  const listAsk = $derived(
    listQuery({
      filters: dashboard.view.filters,
      model: dashboard.sprints,
      search: dashboard.view.query,
      meta: dashboard.meta ?? undefined,
      sort: dashboard.view.listSort,
      collection: dashboard.collection,
    }),
  );
  // Before the render: a project shown lately comes back as it was left, never empty first (T-525)
  $effect.pre(() => {
    const project = dashboard.projectId;
    void listSource.show(
      dashboard.loaded && project ? { project, query: listAsk, withArchive: dashboard.includeArchived } : null,
      dashboard.dataVersion,
    );
  });
</script>

<div class="graph-section" id="graph-section">
  <!-- Every layout: one row, whatever the window (ATM-902) -->
  <div class="view-header">
    <ViewTabs
      views={tabs}
      current={view}
      onselect={selectView}
      {badges}
      visiting={row.visiting}
      onadd={keepTab}
      visitingOff={row.visiting !== null && !featureOn(customization.value, tabFeature('project', row.visiting))}
      idPrefix="tab-"
      panel={(id) => `panel-${id}`}
      label="Project"
    />
  </div>
  <div class="view-panels">
    {#if view === 'kanban' || view === 'list' || view === 'graph'}<ScopeBar />{/if}
    <!-- Inactive panels stay mounted (hidden) so each view keeps its state, e.g. the graph's pan/zoom (FR-2.4) -->
    <div class="view-panel" id="panel-graph" role="tabpanel" aria-labelledby="tab-graph" hidden={view !== 'graph'}>
      <DepGraph />
    </div>
    <div class="view-panel" id="panel-kanban" role="tabpanel" aria-labelledby="tab-kanban" hidden={view !== 'kanban'}>
      <!-- Not while the Inbox shows its own board, over its items (one board on the page at a time) -->
      {#if view !== 'inbox'}<KanbanBoard />{/if}
    </div>
    <div class="view-panel" id="panel-list" role="tabpanel" aria-labelledby="tab-list" hidden={view !== 'list'}>
      <!-- Mounted only while selected, like the Agents tab (T-525): a row per task would otherwise be built again on
           every reload and project switch for a view nobody sees; its folds and its sort are the dashboard state's -->
      {#if view === 'list'}<TaskGrid />{/if}
    </div>
    <div class="view-panel" id="panel-agents" role="tabpanel" aria-labelledby="tab-agents" hidden={view !== 'agents'}>
      <!-- Mounted only while selected: its ~2 elements per task would otherwise re-render on every reload, and its
           state (zoom, Live) lives in the dashboard state anyway -->
      {#if view === 'agents'}<AgentsTab />{/if}
    </div>
    <div
      class="view-panel"
      id="panel-timeline"
      role="tabpanel"
      aria-labelledby="tab-timeline"
      hidden={view !== 'timeline'}
    >
      <!-- Mounted only while selected: it asks the server for its window, and again now and then (ATM-817) -->
      {#if view === 'timeline'}<TimelinePage />{/if}
    </div>
    <div
      class="view-panel"
      id="panel-progress"
      role="tabpanel"
      aria-labelledby="tab-progress"
      hidden={view !== 'progress'}
    >
      <ProgressTab />
    </div>
    <div
      class="view-panel"
      id="panel-project"
      role="tabpanel"
      aria-labelledby="tab-project"
      hidden={view !== 'project'}
    >
      <!-- Mounted only while selected, like the Agents tab: it counts the whole history -->
      {#if view === 'project'}<ProjectTab />{/if}
    </div>
    <div
      class="view-panel"
      id="panel-reviews"
      role="tabpanel"
      aria-labelledby="tab-reviews"
      hidden={view !== 'reviews'}
    >
      <!-- Mounted only while selected: it asks the server for the reviews, and again now and then -->
      {#if view === 'reviews'}<ReviewsTab />{/if}
    </div>
    <div class="view-panel" id="panel-inbox" role="tabpanel" aria-labelledby="tab-inbox" hidden={view !== 'inbox'}>
      <!-- Mounted only while selected: the inbox collection's board and list, over its items (ATM-1172) -->
      {#if view === 'inbox'}<InboxView />{/if}
    </div>
    <div
      class="view-panel"
      id="panel-documents"
      role="tabpanel"
      aria-labelledby="tab-documents"
      hidden={view !== 'documents'}
    >
      <!-- Mounted only while selected: it asks the server for the documents, and again now and then (ATM-766) -->
      {#if view === 'documents'}<DocumentsPage />{/if}
    </div>
  </div>
</div>
