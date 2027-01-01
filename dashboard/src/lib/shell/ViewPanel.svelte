<script lang="ts">
  import { tabEntry, type ViewId } from '../tabs';
  import { availableView, featureOn, rowOf, shownProjectTabs, tabFeature } from '../customization';
  import { tabKeys } from '../held-keys';
  import { heldHints } from '../held-hints.svelte';
  import { keymap } from '../keymap.svelte';
  import { customization, keepTab as keep } from '../customization.svelte';
  import { inboxBadge, inboxQuestions, reviewsWaiting } from '../projects';
  import { dashboard } from '../state.svelte';
  import { shownTab } from '../shown-tab';
  import { clashSource } from '../clash-source.svelte';
  import { shownListQuery } from '../tasks/shown-list';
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
  import Filters from '../tasks/Filters.svelte';
  import ProgressWidget from '../progress/ProgressWidget.svelte';
  import ActivityWidget from '../progress/ActivityWidget.svelte';

  const view = $derived(dashboard.tab);
  const row = $derived(rowOf(availableView(customization.value, 'project', customization.value.project_view), view));
  const tabs = $derived(row.tabs.map((id) => tabEntry('project', id)));
  const keepTab = (tab: ViewId) => keep('project', tab);
  const reviewsForYou = $derived(reviewsWaiting(dashboard.projects.find((p) => p.id === dashboard.projectId)));
  const shownProject = $derived(dashboard.projects.find((p) => p.id === dashboard.projectId));
  const badges: Partial<Record<ViewId, { count: number; says: string; id: string }>> = $derived({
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

  const keys = $derived(tabKeys(shownProjectTabs(customization.value), keymap.value));

  const selectView = (next: ViewId) => next !== view && dashboard.selectTab(next);

  $effect(() => {
    void dashboard.loadedAt;
    if (dashboard.loaded) void clashSource.show(dashboard.projectId);
  });
  const listAsk = $derived(shownListQuery(dashboard));
  $effect.pre(() => {
    const project = dashboard.projectId;
    void listSource.show(
      dashboard.loaded && project ? { project, query: listAsk, withArchive: dashboard.includeArchived } : null,
      dashboard.dataVersion,
    );
  });
</script>

<!-- Under the zoom shell, a task view's own search and Filters, and its Progress and Activity pills (ATM-1443) -->
{#snippet taskTools()}
  <Filters />
  <ProgressWidget />
  <ActivityWidget />
{/snippet}

<div class="graph-section" id="graph-section">
  <!-- Every layout: one row, whatever the window (ATM-902); none under the zoom shell, whose project level chooses the
       view (ATM-1395) -->
  {#if !dashboard.zoomShell}<div class="view-header">
      <ViewTabs
        views={tabs}
        current={view}
        onselect={selectView}
        {badges}
        visiting={row.visiting}
        onadd={keepTab}
        visitingOff={row.visiting !== null && !featureOn(customization.value, tabFeature('project', row.visiting))}
        {keys}
        keysShown={heldHints.shown === 'tabs'}
        idPrefix="tab-"
        panel={(id) => `panel-${id}`}
        label="Project"
      />
    </div>{/if}
  <div class="view-panels">
    {#if view === 'kanban' || view === 'list' || view === 'graph'}<ScopeBar
        tools={dashboard.zoomShell && dashboard.loaded ? taskTools : undefined}
      />{:else if view === 'inbox' && dashboard.zoomShell && dashboard.loaded}<div class="view-tools" id="view-tools">
        {@render taskTools()}
      </div>{/if}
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
      {#if view === 'inbox'}{#key `${shownTab()}:${dashboard.projectId}`}<InboxView />{/key}{/if}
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

<style>
  /* The Inbox's search, Filters and pills under the zoom shell (ATM-1443): a row as the task views' scope bar */
  .view-tools {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-7);
    border-bottom: 1px solid var(--border);
  }
</style>
