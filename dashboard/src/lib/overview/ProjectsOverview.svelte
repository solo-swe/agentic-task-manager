<script lang="ts">
  import { page as router } from '$app/state';
  import { untrack } from 'svelte';
  import { BOARD_SCOPES, withoutActiveSprint } from '../allboard';
  import { ACTIVE_DAYS, isActive, orderProjects } from '../projects';
  import { addressOf, boardHiddenOf, withBoardHidden, type OverviewTab } from '../address';
  import { currentAddress, navigate } from '../navigation';
  import BoardProjects from './BoardProjects.svelte';
  import { dashboard } from '../state.svelte';
  import { tabEntry } from '../tabs';
  import { availableView, featureOn, rowOf, tabFeature } from '../customization';
  import { customization, keepTab as keep } from '../customization.svelte';
  import AllProjectsBoard from './AllProjectsBoard.svelte';
  import AllProjectsList from './AllProjectsList.svelte';
  import AllTimelinePage from '../timeline/AllTimelinePage.svelte';
  import AllTimelineStrip from '../timeline/AllTimelineStrip.svelte';
  import ViewTabs from '../shell/ViewTabs.svelte';
  import InfoTip from '../ui/InfoTip.svelte';
  import OverviewAgents from './OverviewAgents.svelte';
  import OverviewProgress from './OverviewProgress.svelte';
  import OverviewReviews from './OverviewReviews.svelte';
  import ProjectCard from './ProjectCard.svelte';
  import RemoteProjects from './RemoteProjects.svelte';
  import { absentLine, type AbsentMachine } from '../remote-projects';
  import { inApp } from '../api/http';
  import BoardSearch from './BoardSearch.svelte';
  import OverviewActivity from './OverviewActivity.svelte';

  const ordered = $derived(orderProjects(dashboard.present));
  const active = $derived(ordered.filter((p) => isActive(p, dashboard.loadedAt)));
  const shown = $derived(dashboard.overviewActiveOnly ? active : ordered);
  const inactive = $derived(ordered.length - active.length);
  const tab = $derived(dashboard.overviewTab);
  const row = $derived(rowOf(availableView(customization.value, 'all', customization.value.all_projects_view), tab));
  const tabs = $derived(row.tabs.map((id) => tabEntry('all', id)));
  const keepTab = (next: OverviewTab) => keep('all', next);
  const strip = $derived(customization.value.timeline_strip && featureOn(customization.value, 'timeline'));

  const onTasks = $derived(tab === 'board' || tab === 'list');
  const filtered = $derived(onTasks || tab === 'timeline');

  const known = $derived(ordered.map((p) => p.id));
  const addressHidden = $derived(boardHiddenOf(addressOf(router.url), known));
  const hidden = $derived(addressHidden ?? dashboard.boardHidden.filter((id) => known.includes(id)));
  const onTasksShown = $derived(shown.filter((p) => !hidden.includes(p.id)));
  const noSprint = $derived(withoutActiveSprint(onTasksShown, dashboard.boardScope));
  $effect(() => {
    if (filtered && addressHidden === null && hidden.length) {
      untrack(() => navigate(withBoardHidden(currentAddress(), hidden), { replace: true }));
    }
  });
  let absentBefore: AbsentMachine[] = [];
  $effect(() => {
    const now = dashboard.absent;
    const before = absentBefore;
    absentBefore = now;
    untrack(() => void dashboard.loader.machinesChanged(before));
  });
</script>

<!-- On the board, the page doesn't scroll: the board takes the window's height and its columns scroll (T-265) -->
<section class="projects-overview" class:on-board={tab === 'board'} id="projects-overview">
  <!-- Every layout: one row (ATM-902); none under the zoom shell (ATM-1395) -->
  {#if !dashboard.zoomShell}<ViewTabs
      views={tabs}
      current={tab}
      onselect={(next) => next !== tab && dashboard.selectOverviewTab(next)}
      visiting={row.visiting}
      onadd={keepTab}
      visitingOff={row.visiting !== null && !featureOn(customization.value, tabFeature('all', row.visiting))}
      idPrefix="overview-tab-"
      panel={() => 'overview-panel'}
      label="All projects"
    />{/if}
  <div class="projects-toolbar">
    {#if onTasks}
      <!-- The search over every project's tasks: in the title bar, where a project's is (ATM-737: Header); here under
           the zoom shell, whose title bar is the window's (ATM-1443) -->
      {#if dashboard.zoomShell}<BoardSearch />{/if}
      <InfoTip label="all projects' tasks">
        <p>
          What's happening now across your projects: the tasks <strong>to do</strong> (ready ones first),
          <strong>in progress</strong>,
          <strong>waiting for a review</strong> or <strong>blocked</strong>, and those <strong>done</strong>. On the
          Board, at most 30 cards per column; <em>+ N more</em> says how many a project has beyond them. The List shows the
          same tasks, a row each.
        </p>
        <p>
          <em>Active sprints</em> shows each project's active sprint, all of its tasks, done ones too;
          <em>All tasks</em>, every sprint and the backlog, with what was done in the last 24 hours.
        </p>
        <p>
          A task opens its details here, over the page. Each project's full board is its own: the project chip or
          <em>+ N more</em> opens the project.
        </p>
      </InfoTip>
      <!-- The active sprints' tasks (the default) or every task, as before (T-340) -->
      <span class="board-scope" role="group" aria-label="Which tasks the board shows" id="board-scope">
        {#each BOARD_SCOPES as scope (scope)}
          <button
            class:active={dashboard.boardScope === scope}
            aria-pressed={dashboard.boardScope === scope}
            data-scope={scope}
            title={scope === 'active'
              ? "Only the tasks in each project's active sprint"
              : 'Every task: all sprints and the backlog'}
            onclick={() => dashboard.setBoardScope(scope)}>{scope === 'active' ? 'Active sprints' : 'All tasks'}</button
          >
        {/each}
      </span>
      {#if shown.length > 1 || hidden.length}
        <BoardProjects projects={shown} {hidden} onchoose={(next) => dashboard.setBoardHidden(next)} />
      {/if}
      {#if tab === 'board'}
        <label class="projects-active-only"
          ><input
            type="checkbox"
            id="board-group-by-project"
            checked={dashboard.boardGroupByProject}
            onchange={(e) => dashboard.setBoardGroupByProject(e.currentTarget.checked)}
          /> Group by project</label
        >
      {/if}
    {/if}
    {#if tab === 'timeline' && (shown.length > 1 || hidden.length)}
      <BoardProjects projects={shown} {hidden} onchoose={(next) => dashboard.setBoardHidden(next)} />
    {/if}
    {#if inactive}
      <label
        class="projects-active-only"
        title="Hide the projects with no open tasks and no activity in the last {ACTIVE_DAYS} days"
        ><input
          type="checkbox"
          id="active-projects-only"
          checked={dashboard.overviewActiveOnly}
          onchange={(e) => dashboard.setOverviewActiveOnly(e.currentTarget.checked)}
        />
        Hide inactive projects <span class="projects-hidden" id="projects-hidden">({inactive})</span></label
      >
    {/if}
    {#each dashboard.absent as absent (absent.machine)}
      <span class="projects-hidden" data-absent={absent.machine}>{absentLine(absent)}</span>
    {/each}
    {#if onTasks && noSprint.length}
      <!-- So the board isn't empty without a word: these projects have nothing in the active sprints view -->
      <span class="projects-hidden" id="board-no-active-sprint" title={noSprint.map((p) => p.name).join(', ')}
        >{noSprint.length} project{noSprint.length === 1 ? ' has' : 's have'} no active sprint</span
      >
    {/if}
    {#if onTasks && dashboard.zoomShell}<span class="projects-activity"><OverviewActivity /></span>{/if}
  </div>
  <div id="overview-panel" role="tabpanel" aria-labelledby={tabs.length > 1 ? `overview-tab-${tab}` : undefined}>
    {#if filtered && !onTasksShown.length && shown.length}
      <p class="kanban-empty" id="board-none-shown">Every project is left out: choose those to show under Projects.</p>
    {:else if tab === 'timeline'}
      <AllTimelinePage projects={onTasksShown} />
    {:else if tab === 'board'}
      <AllProjectsBoard projects={onTasksShown} />
    {:else if tab === 'list'}
      <AllProjectsList projects={onTasksShown} />
    {:else if tab === 'agents'}
      <OverviewAgents projects={shown} />
    {:else if tab === 'progress'}
      <OverviewProgress projects={shown} />
    {:else if tab === 'reviews'}
      <OverviewReviews projects={shown} />
    {:else}
      <!-- The last two weeks of the projects shown, above their cards (ATM-829), if the user shows it (ATM-903) -->
      {#if shown.length && strip}<AllTimelineStrip projects={shown} />{/if}
      <div class="projects-grid" id="projects-grid">
        {#each shown as project (project.id)}
          <ProjectCard {project} />
        {/each}
      </div>
      <!-- Listed only in the browser: in the app they are projects of the page, with the others (ATM-1039) -->
      {#if !inApp}<RemoteProjects remote={dashboard.remote} />{/if}
    {/if}
  </div>
</section>

<style>
  /* ATM-1144: from app.css; the board's layout, which reaches into AllProjectsBoard's columns, stays there */
  .projects-toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-6);
    margin-bottom: var(--space-6);
    font-size: var(--text-md);
    color: var(--text-muted);
  }
  /* The Omniboard's Active sprints / All tasks switch (T-340), like the graph toolbar's switches */
  .board-scope {
    display: inline-flex;
    align-items: center;
    padding: var(--space-1);
    gap: var(--space-1);
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .board-scope button {
    height: 24px;
    padding: 0 var(--space-5);
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-size: var(--text-sm);
    white-space: nowrap;
    cursor: pointer;
  }
  .board-scope button:hover {
    background: color-mix(in srgb, var(--text) 10%, transparent);
  }
  .board-scope button.active {
    background: var(--surface2);
    color: var(--text);
    font-weight: 600;
    box-shadow: 0 1px 2px color-mix(in srgb, var(--overlay) 35%, transparent);
  }
  .projects-activity {
    margin-left: auto;
  }
  .projects-active-only {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--text);
    cursor: pointer;
  }
  /* All projects' tabs (ATM-902), looking like a project's (T-346) */
  .projects-overview > :global(.view-tabs-row) {
    margin-bottom: var(--space-6);
  }
  .projects-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: var(--space-6);
  }
</style>
