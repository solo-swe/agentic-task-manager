<script lang="ts">
  import type { ProjectStats } from '$generated/api';
  import { BURNDOWN_RANGES, burndown, rangeSprint, rangeStart } from '../burndown';
  import { ACTIVE, BACKLOG, emptyFilters, FILTER_GROUPS, filterTasks } from '../filters';
  import { projectHistory } from './history-source.svelte';
  import { historyTasks } from './task-history';
  import { fromServed } from '../forecast';
  import { dashboard } from '../state.svelte';
  import { loadStats, timeUseOf } from '../stats';
  import BurndownChart from './BurndownChart.svelte';
  import ComponentTable from './ComponentTable.svelte';
  import InfoTip from '../ui/InfoTip.svelte';
  import ReleaseView from './ReleaseView.svelte';
  import SprintTable from './SprintTable.svelte';
  import TimeSplitBar from './TimeSplitBar.svelte';
  import VelocityChart from './VelocityChart.svelte';

  const source = projectHistory;
  $effect(() => {
    const version = dashboard.dataVersion;
    if (dashboard.loaded && dashboard.tab === 'progress') void source.want(dashboard.projectId, version);
  });
  const history = $derived(historyTasks(source.current, true));
  const NO_VALUES = emptyFilters().status;
  const tasks = $derived(
    filterTasks(
      dashboard.search.matches(history, dashboard.view.query),
      { ...dashboard.view.filters, sprint: NO_VALUES, status: NO_VALUES, stage: NO_VALUES },
      dashboard.vocab,
      dashboard.sprints,
    ),
  );

  const now = $derived.by(() => {
    void history;
    void tasks;
    return Date.now();
  });
  const applies = (g: (typeof FILTER_GROUPS)[number]) => g !== 'sprint' && g !== 'status' && g !== 'stage';
  const filtered = $derived(
    dashboard.view.query.trim() !== '' || FILTER_GROUPS.some((g) => applies(g) && dashboard.view.filters[g].size > 0),
  );
  const ignored = $derived((['status', 'stage'] as const).filter((g) => dashboard.view.filters[g].size > 0));
  const applied = $derived(
    [
      ...FILTER_GROUPS.filter((g) => applies(g) && dashboard.view.filters[g].size > 0).map(
        (g) => `${g === 'agent' ? 'started by' : g} ${[...dashboard.view.filters[g]].join(', ')}`,
      ),
      ...(dashboard.view.query.trim() ? [`“${dashboard.view.query.trim()}”`] : []),
    ].join(' · '),
  );
  const model = $derived(dashboard.sprints);
  const whole = $derived(fromServed(dashboard.stats?.forecast, model));
  let served = $state.raw<ProjectStats | null>(null);
  const forecast = $derived(filtered && served ? fromServed(served.forecast, model) : whole);
  const selected = $derived(
    dashboard.view.progressSprint === ACTIVE
      ? (model.sprints.find((s) => s.state === 'active')?.id ?? null)
      : dashboard.view.progressSprint,
  );
  const focus = $derived(selected !== null && forecast.sprints.some((s) => s.key === selected) ? selected : undefined);
  const label = (key: string) => (key === BACKLOG ? 'the backlog' : key);
  const range = $derived(dashboard.view.progressRange);
  const from = $derived(rangeStart(range, history, whole, now, focus, model));
  const current = $derived(rangeSprint(whole, focus));
  const RANGE_LABELS = $derived({
    sprint: current === undefined ? 'This sprint' : `Since ${label(current)} started`,
    '14d': 'Last 14 days',
    all: 'All time',
  });
  const chart = $derived(burndown(tasks, forecast, now, focus, from, model));
  const until = $derived.by(() => {
    const sprint = focus === undefined ? undefined : model.sprints.find((s) => s.id === focus);
    const end = sprint?.state === 'closed' ? Date.parse(sprint.end ?? '') : NaN;
    return Number.isNaN(end) || end >= now ? undefined : end;
  });
  let statsAsked: { key: string; stats: ProjectStats | null; count: number } = { key: '', stats: null, count: 0 };
  $effect(() => {
    const project = dashboard.projectId;
    const stats = dashboard.stats;
    if (!project || dashboard.tab !== 'progress') return;
    const ids = filtered ? tasks.map((t) => t.id) : undefined;
    const key = JSON.stringify([project, ids ?? null, from === undefined ? null : Math.floor(from / 60_000), until]);
    if (key === statsAsked.key && stats === statsAsked.stats) return;
    const count = statsAsked.count + 1;
    statsAsked = { key, stats, count };
    const request = {
      ...(ids ? { tasks: ids } : {}),
      ...(from !== undefined ? { from, ...(until !== undefined ? { to: until } : {}) } : {}),
    };
    loadStats(project, request)
      .then((answer) => {
        if (count === statsAsked.count) served = answer;
      })
      .catch((e: unknown) => console.error('Loading the stats failed:', e));
  });
  const use = $derived(timeUseOf(served ? served.time_use : dashboard.stats?.time_use));

  const focusTasks = $derived(
    focus === undefined ? tasks : tasks.filter((t) => (model.sprintOf(t) ?? BACKLOG) === focus),
  );
  const focusLabel = $derived(
    (focus === undefined ? 'All sprints' : focus === BACKLOG ? 'Backlog' : focus) +
      (filtered ? ' · matching tasks' : ''),
  );

  const toggle = (key: string) => (dashboard.view.progressSprint = focus === key ? null : key);
</script>

<div class="progress-view" id="progress">
  {#if filtered || ignored.length}
    <div class="progress-filter-banner" id="progress-filter-banner" role="status">
      {#if filtered}
        <span
          >Showing <strong>{tasks.length}</strong> of {history.length} tasks: {applied}. Counts, bars and the burndown
          are the matching tasks'; when a sprint finishes is the whole sprint's.</span
        >
      {/if}
      {#if ignored.length}
        <span id="progress-filter-ignored"
          >{ignored.map((g) => (g === 'status' ? 'Status' : 'Stage')).join(' and ')} filter not applied here: progress is
          the split by status.</span
        >
      {/if}
      <button class="link-button" id="progress-clear-filters" onclick={() => dashboard.view.clearFilters()}
        >Clear filters</button
      >
    </div>
  {/if}
  {#if source.current === null}
    <!-- Nothing until atm's history comes: no "no tasks" note that the first answer takes back -->
  {:else if tasks.length === 0}
    <div class="progress-empty">No tasks match current filters</div>
  {:else}
    <div class="burndown-scope-row">
      <h3 class="burndown-title">
        Burndown ·
        <span class="burndown-focus" id="burndown-focus"
          >{focus === undefined ? 'All sprints' : focus === BACKLOG ? 'Backlog' : focus}{filtered
            ? ' · matching tasks'
            : ''}</span
        >
        <InfoTip label="the burndown" id="burndown-info">
          <p>
            <strong>Scope</strong> is how many tasks existed at each moment (skipped ones left out);
            <strong>Remaining</strong> is how many of them weren't done yet. Scope steps up when tasks are added; Remaining
            steps down as tasks are finished. A closed sprint's burndown ends where it closed; an open one's due date is marked.
          </p>
          <p>
            The dashed line is the <strong>forecast</strong>: the agents' pace (the middle of their last 10 tasks, the
            shaded fan its usual spread) times the work left, sprint by sprint. Tasks in review or blocked wait on
            people, not agents, so the forecast ends at their number, not at zero.
          </p>
          <p>
            It assumes <strong>one agent, one task at a time</strong>: parallel agents finish sooner. Tasks done
            <strong>with you</strong> are left out of the pace, as they include time spent waiting on you. Filters choose
            the lines, not the pace.
          </p>
        </InfoTip>
      </h3>
      {#if focus !== undefined}
        <button class="burndown-all" onclick={() => (dashboard.view.progressSprint = null)}>Show all sprints</button>
      {/if}
      <span class="activity-range burndown-range" id="burndown-range" role="group" aria-label="Time range">
        {#each BURNDOWN_RANGES as option (option)}
          <button
            class:active={range === option}
            aria-pressed={range === option}
            data-range={option}
            onclick={() => (dashboard.view.progressRange = option)}>{RANGE_LABELS[option]}</button
          >
        {/each}
      </span>
    </div>
    {#if chart.untimed}
      <p class="progress-empty" id="burndown-empty">
        No timeline yet: tasks get times when agents start and finish them.
      </p>
    {:else}
      <BurndownChart data={chart} {now} />
    {/if}
    <SprintTable {forecast} {now} selected={focus} onselect={toggle} />
    <ComponentTable tasks={focusTasks} scope={focusLabel} />
    <VelocityChart />
    <ReleaseView />
    {#if use}
      <section class="progress-time-use" aria-label="Where the time went">
        <TimeSplitBar {use} id="progress-time-use" />
      </section>
    {/if}
  {/if}
</div>

<style>
  /* ATM-1144: from app.css */
  .progress-view {
    padding: 0 var(--space-2);
  }
  /* Which tasks the tab shows when the search or filters pick a slice (T-239) */
  .progress-filter-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-2) var(--space-6);
    margin-bottom: var(--space-6);
    padding: var(--space-4) var(--space-6);
    border: 1px solid var(--border);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius-md);
    background: var(--surface);
    font-size: var(--text-md);
    color: var(--text-muted);
  }
  .progress-filter-banner strong {
    color: var(--text);
  }
  .progress-filter-banner .link-button {
    margin-left: auto;
    background: none;
    border: none;
    padding: 0;
    font: inherit;
    color: var(--accent);
    cursor: pointer;
  }
  .progress-filter-banner .link-button:hover {
    text-decoration: underline;
  }
  .burndown-all {
    background: none;
    border: none;
    padding: 0;
    font: inherit;
    font-size: var(--text-sm);
    color: var(--accent);
    cursor: pointer;
  }
  /* Where the time went, for the burndown's range (T-242) */
  .progress-time-use {
    margin-top: var(--space-9);
    max-width: 640px;
  }
</style>
