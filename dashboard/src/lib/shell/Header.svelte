<script lang="ts">
  // The title bar of the current page: a project's (counts, charts, filters), or a page without a project (the
  // overview of all projects, how to add a project, an unknown project; lib/routes.ts)
  import { dashboard } from '../state.svelte';
  import { needsYouItems } from '../waiting';
  import Filters from '../tasks/Filters.svelte';
  import NeedsYouMenu from './NeedsYouMenu.svelte';
  import ActivityWidget from '../progress/ActivityWidget.svelte';
  import BoardSearch from '../overview/BoardSearch.svelte';
  import ReviewSearch from '../reviews/ReviewSearch.svelte';
  import { offeredReviewSearch } from '../reviews/search.svelte';
  import OverviewActivity from '../overview/OverviewActivity.svelte';
  import ProgressWidget from '../progress/ProgressWidget.svelte';
  import TitleBar from './TitleBar.svelte';
  import AppTitleBar from './AppTitleBar.svelte';
  import SettingsMenu from './SettingsMenu.svelte';
  import { inApp } from '../api/http';
  import { openReviewPage } from '../reviews/open';
  import { hostsPageBars } from './title-bar.svelte';

  /** On a task's or a document's own page (App.svelte knows it from the address): it puts its own title in the bar */
  let { ownPage = false }: { ownPage?: boolean } = $props();

  const onProject = $derived(dashboard.route.page === 'project');
  // A project's page is titled by its name alone (T-271); while loading, the name it had (kept, or as the workspace
  // lists it: T-525, the title no longer flips to "Task Dashboard" and back on a switch), and without one "Task
  // Dashboard"
  const route = $derived(dashboard.route);
  const title = $derived(
    route.page === 'project'
      ? dashboard.loaded
        ? dashboard.projectName
        : (dashboard.nameOf(route.id) ?? 'Task Dashboard')
      : route.page === 'overview'
        ? 'Projects Overview'
        : 'Task Dashboard',
  );
  // The sprints the tasks are in (an unmigrated project's phases, read as sprints) and the backlog (SR-7.6)
  const inSprint = $derived(dashboard.tasks.map((t) => dashboard.sprints.sprintOf(t)));
  const sprintCount = $derived(new Set(inSprint.filter(Boolean)).size);
  const backlogCount = $derived(inSprint.filter((s) => !s).length);
  const counts = $derived(
    `${dashboard.tasks.length} tasks` +
      (sprintCount ? ` across ${sprintCount} sprint${sprintCount !== 1 ? 's' : ''}` : '') +
      (backlogCount && sprintCount ? ` · ${backlogCount} in the backlog` : ''),
  );
  // Tasks that need the user: in review, or blocked on a question for the user (D-3.3)
  // With you: only the active sprint's, ready to start (T-347), as atm's summary counts them
  // And the project's reviews waiting on the user (ATM-575), from its summary: in the same chip, after the tasks; a
  // task in review through one of them is listed once, as its review (ATM-640)
  const reviewsNeedingYou = $derived(
    dashboard.projects.find((p) => p.id === dashboard.projectId)?.summary?.needs_you_reviews ?? [],
  );
  // As atm says each task needs you (ATM-717: `derived.needs_you`)
  const needYou = $derived(needsYouItems(dashboard.tasks, reviewsNeedingYou));
  const present = $derived(dashboard.projects.filter((p) => !p.missing));
  // All projects' Board or List: the pages its search searches (ATM-737)
  const onAllTasks = $derived(
    route.page === 'overview' && (dashboard.overviewTab === 'board' || dashboard.overviewTab === 'list'),
  );
  // A reviews list's search, while one is shown (a project's Code Reviews, All's): the title bar's (ATM-738)
  const reviewSearch = $derived(offeredReviewSearch());
  // The app's project-focused layout (ATM-804): the tab's scope and its chevron in the tab, as the webapp's title has
  // them; tab-focused, the sidebar's scope does that job
  const chooser = $derived(inApp && !dashboard.withSidebar);
  // Tab-focused, the app's title bar carries the tab's bar (ATM-830): no row of its own under it
  const hosted = $derived(hostsPageBars());
  // There, the tasks' search, counts and pills only where they are about the tasks shown: a project's Board, List and
  // Dependencies, and its Inbox's board and list (ATM-1172), not its Timeline, Overview or a task's or a document's own
  // page (which put their own title there); a reviews list keeps its search (Hakan, CR-228)
  const onTaskViews = $derived(
    onProject &&
      !ownPage &&
      (dashboard.tab === 'kanban' ||
        dashboard.tab === 'list' ||
        dashboard.tab === 'graph' ||
        dashboard.tab === 'inbox'),
  );
  // All projects': its Overview, Board and List (its search on those two)
  const onAllShown = $derived(route.page === 'overview' && (onAllTasks || dashboard.overviewTab === 'projects'));
</script>

<!-- What a project's page says of itself: its counts, the archive's toggle, what needs you -->
{#snippet projectSubtitle()}
  {#if dashboard.loaded}
    <!-- One text node when nothing is archived, as before the archive existed (screenshots compare glyphs exactly) -->
    {#if dashboard.archivedCount}
      <!-- The archive one click away (T-354, found in T-277): it toggles Include archived -->
      {counts} ·
      <button
        class="archived-toggle"
        id="archived-count"
        aria-pressed={dashboard.includeArchived}
        title={dashboard.includeArchived
          ? 'Hide the archived tasks again'
          : 'Show the archived tasks too (search, List, Graph, Agents)'}
        onclick={() => dashboard.setIncludeArchived(!dashboard.includeArchived)}
        >{dashboard.includeArchived ? 'showing ' : ''}{dashboard.archivedCount} archived</button
      >{hosted ? '' : ' — loaded from tasks.json'}
    {:else}
      <!-- In the title bar, the counts alone: where they're loaded from is the webapp's word -->
      {hosted ? counts : `${counts} — loaded from tasks.json`}
    {/if}
    <NeedsYouMenu
      items={needYou}
      onopen={(id) => dashboard.showDetail(id)}
      reviews={reviewsNeedingYou}
      onreview={(reference) => dashboard.projectId && openReviewPage(dashboard.projectId, reference)}
      chipId="attention-count"
      menuId="needs-you-menu"
    />
  {:else}
    Loading tasks.json…
  {/if}
{/snippet}
<!-- And All projects' page: how many projects -->
{#snippet overviewSubtitle()}
  {#if !dashboard.projectsLoaded}
    Loading projects…
  {:else}
    {present.length} project{present.length === 1 ? '' : 's'}
  {/if}
{/snippet}

<!-- A project's search and Filters, and its Progress and Activity pills: the browser's title bar has them together, the
     app's in two places (search and Filters before the tabs) -->
{#snippet projectSearch()}
  <!-- On the Code Reviews tab its list's search instead (ATM-738): one search where a page's search is, the page's own -->
  {#if reviewSearch}<ReviewSearch offered={reviewSearch} />{:else}<Filters />{/if}
{/snippet}
{#snippet projectPills()}
  <ProgressWidget />
  <ActivityWidget />
{/snippet}
{#snippet projectCharts()}
  {#if dashboard.loaded}
    <!-- Search and the Filters popup sit with the charts (T-323): no row of their own -->
    <div class="topbar-charts">
      {@render projectSearch()}
      {@render projectPills()}
    </div>
  {/if}
{/snippet}
<!-- All projects' search where a project's search is: on the pages that search every project's tasks (the Board and
     the List, ATM-737), and on Code Reviews its list's (ATM-738); and its activity -->
{#snippet overviewSearch()}
  {#if onAllTasks}<BoardSearch />{:else if reviewSearch}<ReviewSearch offered={reviewSearch} />{/if}
{/snippet}
{#snippet overviewPills()}
  <!-- Every project's activity together (T-328) -->
  {#if dashboard.route.page === 'overview'}<OverviewActivity />{/if}
{/snippet}
{#snippet overviewCharts()}
  {#if dashboard.route.page === 'overview'}
    <div class="topbar-charts">{@render overviewSearch()}{@render overviewPills()}</div>
  {/if}
{/snippet}

<!-- The atm app's own title bar (T-513): the window's, its tabs; at its right end the ⋯ (no workspace switcher: the
     sidebar's icons and the Workspaces menu switch, docs/workspaces-sidebar-design.md §7);
     inside the tab, the subtitle line, a project's search and Filters before it (Hakan), and at its right end the
     tab's pills: a project's Progress and Activity (T-530), All projects' activity (ATM-736). They are the tab's
     scope's, not the window's -->
{#snippet tabSearch()}
  {#if dashboard.loaded}{@render projectSearch()}{/if}
{/snippet}
{#snippet tabPills()}
  {#if dashboard.loaded}{@render projectPills()}{/if}
{/snippet}
{#snippet appEnd()}
  <SettingsMenu />
{/snippet}
{#if hosted}
  <!-- Tab-focused (ATM-830): the tab's search, summary and pills in the window's title bar, the page right under it -->
  {#if onProject}
    <AppTitleBar
      {title}
      end={appEnd}
      lead={onTaskViews || (reviewSearch && !ownPage) ? tabSearch : undefined}
      summary={onTaskViews ? projectSubtitle : undefined}
      trail={onTaskViews ? tabPills : undefined}
    />
  {:else}
    <AppTitleBar
      {title}
      end={appEnd}
      lead={onAllTasks || reviewSearch ? overviewSearch : undefined}
      summary={onAllShown ? overviewSubtitle : undefined}
      trail={onAllShown ? overviewPills : undefined}
    />
  {/if}
{:else}
  {#if inApp}<AppTitleBar {title} end={appEnd} />{/if}
  {#if onProject}
    <TitleBar
      {title}
      inTab={inApp}
      {chooser}
      charts={projectCharts}
      lead={tabSearch}
      trail={inApp ? tabPills : undefined}
      subtitle={projectSubtitle}
    />
  {:else}
    <TitleBar
      {title}
      selector={dashboard.projects.length > 0}
      inTab={inApp}
      chooser={chooser && dashboard.projects.length > 0}
      charts={overviewCharts}
      lead={inApp && (onAllTasks || reviewSearch) ? overviewSearch : undefined}
      trail={inApp && route.page === 'overview' ? overviewPills : undefined}
      subtitle={overviewSubtitle}
    />
  {/if}
{/if}

<style>
  /* ATM-1144: from app.css. The subtitle's "N archived": a toggle for Include archived (T-354), looking like a link */
  .archived-toggle {
    padding: 0;
    border: none;
    background: none;
    font: inherit;
    color: var(--accent);
    cursor: pointer;
    text-decoration: underline dotted;
    text-underline-offset: 3px;
  }
  .archived-toggle:hover {
    text-decoration-style: solid;
  }
</style>
