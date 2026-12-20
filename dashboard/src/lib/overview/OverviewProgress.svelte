<script lang="ts">
  // The overview's Progress tab (T-329): each shown project's done of total, its active sprint and open releases (a row
  // opens the project's own Progress tab), then every project's tasks together in one burndown, and tasks done per day,
  // week or month, stacked by project (their sprints don't line up, so velocity is by period here). From the projects'
  // summaries, atm's figures (ATM-722): no project's tasks are loaded for it
  import { formatDate } from '../timeline';
  import type { ProjectEntry } from '../load';
  import { overviewBurndown, progressRows, velocityOf, VELOCITY_UNITS, type VelocityUnit } from '../overview-data';
  import { phaseColor } from '../theme';
  import { dueText } from '../sprints';
  import { dashboard } from '../state.svelte';
  import BurndownChart from '../progress/BurndownChart.svelte';
  import ProjectLogo from '../ui/ProjectLogo.svelte';

  let { projects }: { projects: readonly ProjectEntry[] } = $props();

  const now = $derived(dashboard.loadedAt);
  const rows = $derived(progressRows(projects));
  // The projects with figures, in the rows' order: the velocity's stacks and legend
  const sources = $derived(rows.map((r) => r.project));

  // Every project's burndown as one, last 14 days or all time
  let range = $state<'14d' | 'all'>('14d');
  const chart = $derived(overviewBurndown(sources, now, range === '14d' ? now - 14 * 86_400_000 : undefined));
  // Tasks done per day, week or month (the projects' sprints don't line up), stacked by project
  let unit = $state<VelocityUnit>('week');
  const velocity = $derived(velocityOf(sources, now, unit));
  const maxBar = $derived(Math.max(1, ...velocity.bars.map((b) => b.total)));
  const height = (n: number) => `${(n / maxBar) * 100}%`;
  const average = $derived(Math.round(velocity.average * 10) / 10);
  const pct = (done: number, total: number) => (total ? Math.round((100 * done) / total) : 0);
</script>

<div class="overview-progress" id="overview-progress">
  {#if !rows.length}
    <p class="progress-empty">No projects to show</p>
  {:else}
    <section class="overview-progress-projects" aria-label="Each project">
      {#each rows as row (row.project.id)}
        <button
          class="overview-progress-row"
          data-id={row.project.id}
          title="Open {row.project.name}'s Progress tab"
          onclick={() => dashboard.openProject(row.project.id, { view: 'progress' })}
        >
          <span class="overview-progress-name"
            ><ProjectLogo project={row.project} size={20} /><span>{row.project.name}</span></span
          >
          <span class="overview-progress-total">
            <span class="overview-progress-bar" aria-hidden="true"
              ><span style:width="{pct(row.done, row.total)}%"></span></span
            >
            <span class="overview-progress-count">{row.done} / {row.total} · {pct(row.done, row.total)}%</span>
          </span>
          <span class="overview-progress-sprint" title={row.sprint?.goal ?? null}>
            {#if row.sprint}
              <span class="project-card-label">Sprint</span>
              <strong>{row.sprint.id}</strong>
              <span>{row.sprint.done} / {row.sprint.total}</span>
              {#if row.sprint.days_left !== undefined}<span class="muted" class:overdue={row.sprint.days_left < 0}
                  >· {dueText(row.sprint.days_left)}</span
                >{/if}
            {:else}
              <span class="muted">No active sprint</span>
            {/if}
          </span>
          <span class="overview-progress-releases">
            {#each row.releases as r (r.id)}
              <span class="overview-progress-release" title={r.name ?? r.id}>{r.id} {r.done}/{r.total}</span>
            {:else}
              <span class="muted">No open release</span>
            {/each}
          </span>
        </button>
      {/each}
    </section>

    <div class="burndown-scope-row">
      <h3 class="burndown-title">Burndown · <span class="burndown-focus">every project</span></h3>
      <span class="activity-range burndown-range" id="overview-burndown-range" role="group" aria-label="Time range">
        {#each [['14d', 'Last 14 days'], ['all', 'All time']] as const as [option, label] (option)}
          <button
            class:active={range === option}
            aria-pressed={range === option}
            data-range={option}
            onclick={() => (range = option)}>{label}</button
          >
        {/each}
      </span>
    </div>
    {#if chart.untimed || !chart.points.length}
      <p class="progress-empty">No timeline yet: tasks get times when agents start and finish them.</p>
    {:else}
      <BurndownChart data={chart} {now} />
    {/if}

    <section class="velocity" id="overview-velocity" aria-label="Velocity">
      <div class="burndown-scope-row">
        <h3 class="burndown-title">
          Velocity <span class="velocity-sub"
            >tasks done per {unit}, the last {velocity.bars.length} · average {average}</span
          >
        </h3>
        <span class="activity-range burndown-range" id="overview-velocity-unit" role="group" aria-label="Per">
          {#each VELOCITY_UNITS as u (u.unit)}
            <button
              class:active={unit === u.unit}
              aria-pressed={unit === u.unit}
              data-unit={u.unit}
              onclick={() => (unit = u.unit)}>{u.label}</button
            >
          {/each}
        </span>
      </div>
      <!-- A color per project, stacked in the projects' order (T-329 review) -->
      <div class="velocity-legend" aria-hidden="true">
        {#each sources as s, i (s.id)}
          <span><span class="legend-swatch" style:background={phaseColor(i)}></span>{s.name}</span>
        {/each}
      </div>
      <div
        class="velocity-plot"
        role="img"
        aria-label="Tasks done per {unit}: {velocity.bars.map((b) => b.total).join(', ')}; average {average}"
      >
        <div class="velocity-average" style:bottom={height(velocity.average)} aria-hidden="true">
          <span>avg {average}</span>
        </div>
        {#each velocity.bars as b (b.start)}
          <div
            class="velocity-column"
            title="{unit === 'day'
              ? formatDate(b.start + 1)
              : `From ${formatDate(b.start)}`}: {b.total} done{b.byProject
              .map((n, i) => (n ? `\n${sources[i].name}: ${n}` : ''))
              .join('')}"
          >
            <span class="velocity-stack" style:height={height(b.total)}>
              {#each b.byProject as n, i (i)}
                {#if n}<span class="velocity-segment" style:flex-grow={n} style:background={phaseColor(i)}></span>{/if}
              {/each}
            </span>
            <span class="velocity-value" style:bottom={height(b.total)}>{b.total}</span>
          </div>
        {/each}
      </div>
      <div class="velocity-names" aria-hidden="true">
        {#each velocity.bars as b (b.start)}<span>{formatDate(b.start + (unit === 'day' ? 1 : 0))}</span>{/each}
      </div>
    </section>
  {/if}
</div>

<style>
  /* ATM-1144: from app.css. The overview's Progress tab (T-329): a row per project, then the burndown and velocity of
     all of them */
  .overview-progress {
    display: flex;
    flex-direction: column;
    gap: var(--space-7);
    min-width: 0;
  }
  .overview-progress-projects {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .overview-progress-row {
    display: grid;
    grid-template-columns: minmax(160px, 1.2fr) minmax(160px, 1fr) minmax(200px, 1.4fr) minmax(140px, 1fr);
    align-items: center;
    gap: var(--space-7);
    padding: var(--space-5) var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--text-md);
    text-align: left;
    cursor: pointer;
  }
  .overview-progress-row:hover {
    border-color: color-mix(in srgb, var(--accent) 50%, var(--border));
  }
  .overview-progress-row > span {
    min-width: 0;
  }
  .overview-progress-name {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    font-weight: 600;
  }
  .overview-progress-name > span:last-child,
  .overview-progress-sprint strong {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .overview-progress-total {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  .overview-progress-bar {
    flex: 1;
    height: 6px;
    border-radius: var(--radius-sm);
    background: var(--surface2);
    overflow: hidden;
  }
  .overview-progress-bar > span {
    display: block;
    height: 100%;
    background: var(--green);
  }
  .overview-progress-count {
    flex-shrink: 0;
    font-size: var(--text-sm);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .overview-progress-sprint {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    white-space: nowrap;
  }
  .overview-progress-sprint .overdue {
    color: var(--red);
  }
  .overview-progress-releases {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }
  .overview-progress-release {
    padding: var(--space-1) var(--space-3);
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--purple) 12%, transparent);
    color: var(--purple);
    font-variant-numeric: tabular-nums;
  }
  .overview-progress .muted {
    color: var(--text-muted);
  }
  @media (max-width: 900px) {
    .overview-progress-row {
      grid-template-columns: 1fr 1fr;
    }
  }
  /* The velocity (T-329): a column stacked by project, oldest project at the bottom, a color each; the chart's frame
     is shared with the Progress tab's (app.css) */
  .velocity-stack {
    position: absolute;
    bottom: 0;
    left: 50%;
    display: flex;
    flex-direction: column-reverse;
    width: min(60%, 36px);
    transform: translateX(-50%);
    border-radius: var(--radius-sm) var(--radius-sm) 0 0;
    overflow: hidden;
  }
  .velocity-segment {
    flex-basis: 0;
    min-height: 2px;
  }
  .velocity-column:hover .velocity-stack {
    filter: brightness(1.15);
  }
  .velocity-legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-6);
    margin-top: var(--space-2);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .velocity-legend > span {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
</style>
