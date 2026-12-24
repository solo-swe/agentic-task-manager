<script lang="ts">
  import { Popover } from 'bits-ui';
  import {
    ACTIVITY_PRESET_LABELS,
    ACTIVITY_PRESETS,
    activitySeries,
    ongoing,
    periodPhrase,
    PRESET_BUCKET_MS,
    rangeLabel,
    rangeAxis,
    rangeWindow,
    sparklineTitle,
    STEPPED_PRESETS,
    type ActivityPreset,
    type ActivityRange,
    type ActivitySeries,
  } from '../insights';
  import type { ClaimMap } from '../claims';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { dashboard } from '../state.svelte';
  import { timeUse } from '../timeuse';
  import type { Task } from '../types';
  import ActivityDeepDive from './ActivityDeepDive.svelte';
  import { projectHistory } from './history-source.svelte';
  import { historyTasks } from './task-history';
  import Icon from '../ui/Icon.svelte';
  import InfoTip from '../ui/InfoTip.svelte';

  // A project's Activity by default. The overview's (T-328) gives every project's tasks and claims (`source`, with
  // the default vocabulary's statuses, and the same tasks by project with the projects' colors), its own period
  // (`view`) and how to open a task (`onopen`)
  let {
    source = undefined,
    view = dashboard.view,
    onopen = undefined,
  }: {
    source?: {
      /** Every project's tasks, the archived ones too (T-355), and by project for the charts */
      tasks: Task[];
      claims: ClaimMap;
      byProject: Task[];
      /** The pill's: the task files' alone, by project (ATM-739); and whether a project has an archive */
      liveByProject: Task[];
      archived: boolean;
      projects: { name: string; color: string }[];
      of: (worker: string) => string;
    };
    view?: { activityRange: ActivityRange };
    onopen?: (id: string) => void;
  } = $props();
  // A project's reads its own (ATM-1232): atm's history of the project, asked again with each change, not the tasks
  // loaded into the page; its archive's too, which the deep dive counts (D-5.2). The Progress tab's too, asked once a
  // change (ATM-1238)
  const own = projectHistory;
  $effect(() => {
    const version = dashboard.dataVersion;
    if (!source && dashboard.loaded) void own.want(dashboard.projectId, version);
  });
  const working = $derived(source ? [] : historyTasks(own.current, false));
  const tasks = $derived(source ? source.tasks : historyTasks(own.current, true));
  const claims = $derived(source ? source.claims : dashboard.claims);
  // The overview's charts are by project, in the projects' colors (T-328 review)
  const charted = $derived(source ? source.byProject : tasks);
  const colors = $derived(new Map(source?.projects.map((p) => [p.name, p.color]) ?? []));
  const group = $derived(
    source
      ? {
          color: (p: string) => colors.get(p) ?? 'var(--text-muted)',
          of: source.of,
          order: source.projects.map((p) => p.name),
        }
      : undefined,
  );

  // As the user's customization has the pills (ATM-906, §5.3): hidden, basic (the sparkline as plain information, its
  // tooltip saying what it is) or advanced (a button that opens the deep dive). Hidden too with Activity off (ATM-964)
  const pills = $derived(featureOn(customization.value, 'activity') ? customization.value.pills : 'hidden');
  // Compact: completions per period (bars) with their rolling average (line, same scale). Click: the deep dive.
  // The pill charts the task files' completions alone, never the archive's (ATM-739, Hakan): the same chart every
  // time, whether a view has loaded the archive or not. The deep dive counts the archive too (D-5.2)
  const series = $derived(activitySeries(source ? source.liveByProject : working, null, dashboard.loadedAt));
  const archiveLeftOut = $derived(source ? source.archived : (own.current?.archived.length ?? 0) > 0);
  let open = $state(false);

  // The panel shows the chosen period (saved with the view); the pill always shows all time
  const range = $derived(view.activityRange);
  const period = $derived(rangeWindow(range, dashboard.loadedAt));
  // Each stepped period in its natural bucket: a week per day, a day per hour (PRESET_BUCKET_MS)
  const detail = $derived(
    range.preset === 'all'
      ? activitySeries(charted, null, dashboard.loadedAt)
      : // The whole period on the time axis (T-350): what is still to come stays empty
        activitySeries(
          charted,
          rangeAxis(range, dashboard.loadedAt),
          dashboard.loadedAt,
          PRESET_BUCKET_MS[range.preset],
        ),
  );
  const phrase = $derived(periodPhrase(range, dashboard.loadedAt));
  // Where the time went in the period (timeuse.ts, shared with the Progress tab), and who works now: from the live
  // claims, only for a period that runs up to now (T-246)
  const use = $derived(open ? timeUse(tasks, period, dashboard.loadedAt) : null);
  const workingNow = $derived(
    !period || period.end >= dashboard.loadedAt ? new Set([...claims.values()].map((c) => c.agent)).size : null,
  );

  // <input type="datetime-local"> works in local time without seconds
  const toInput = (t: number) => {
    const d = new Date(t - new Date(t).getTimezoneOffset() * 60_000);
    return d.toISOString().slice(0, 16);
  };
  const fromInput = (v: string) => (v ? new Date(v).getTime() : NaN);

  const stepped = $derived(STEPPED_PRESETS.includes(range.preset));
  const offset = $derived(range.offset ?? 0);
  // ‹ › move a whole hour/day/week/month back or forward, never past now
  const stepPeriod = (by: number) => (view.activityRange = { preset: range.preset, offset: Math.min(0, offset + by) });

  function choose(preset: ActivityPreset) {
    if (preset !== 'custom') return (view.activityRange = { preset });
    // Start a custom range from what is shown now
    const shown =
      period ?? (detail?.buckets.length ? { start: detail.buckets[0].start, end: dashboard.loadedAt } : null);
    const end = shown?.end ?? dashboard.loadedAt;
    view.activityRange = { preset, from: shown?.start ?? end - 24 * 3_600_000, to: end };
  }

  function setCustom(which: 'from' | 'to', value: string) {
    const t = fromInput(value);
    if (Number.isNaN(t) || range.preset !== 'custom') return;
    const next = { ...range, [which]: t };
    if (next.from! < next.to!) view.activityRange = next;
  }

  const W = 120;
  const H = 18;
  const max = $derived(series ? Math.max(1, ...series.buckets.map((b) => b.completed.length)) : 1);
  const step = $derived(series ? W / series.buckets.length : W);
  const y = (v: number) => H - (v / max) * (H - 2);
  const avgPath = $derived(
    series
      ? series.buckets.map((b, i) => `${i ? 'L' : 'M'}${(i + 0.5) * step},${y(b.average).toFixed(1)}`).join(' ')
      : '',
  );
</script>

{#snippet sparkline(shown: ActivitySeries)}
  <span class="widget-body">
    <svg class="sparkline" width={W} height={H} viewBox="0 0 {W} {H}" aria-hidden="true">
      {#each shown.buckets as b, i (b.start)}
        {#if b.completed.length && group}
          <!-- On the overview, stacked by project in their colors (T-328 review) -->
          {#each group.order.filter((p) => b.byType[p]) as p, j (p)}
            {@const below = group.order
              .filter((q) => b.byType[q])
              .slice(0, j)
              .reduce((n, q) => n + b.byType[q], 0)}
            <rect
              class:ongoing={ongoing(b, dashboard.loadedAt)}
              x={i * step + 1}
              y={y(below + b.byType[p])}
              width={Math.max(1, step - 2)}
              height={y(below) - y(below + b.byType[p])}
              fill={group.color(p)}
            />
          {/each}
        {:else if b.completed.length}
          <!-- The current period, not over yet, lighter: it would otherwise look like a drop -->
          <rect
            class:ongoing={ongoing(b, dashboard.loadedAt)}
            x={i * step + 1}
            y={y(b.completed.length)}
            width={Math.max(1, step - 2)}
            height={H - y(b.completed.length)}
            rx="1.5"
            fill="var(--series-remaining)"
          />
        {/if}
      {/each}
      <path d={avgPath} fill="none" stroke="var(--series-scope)" stroke-width="1.5" stroke-linejoin="round" />
    </svg>
  </span>
{/snippet}

{#if series && pills === 'basic'}
  <div class="widget">
    <span
      class="widget-card activity-card widget-basic"
      id="activity-card"
      role="img"
      title={sparklineTitle(series, dashboard.loadedAt, archiveLeftOut, false)}
      aria-label="Activity: {series.totalCompleted} tasks completed{archiveLeftOut ? ', archived tasks left out' : ''}"
      >{@render sparkline(series)}</span
    >
  </div>
{:else if series && pills === 'advanced'}
  <!-- A Bits UI popover (ATM-745): Escape or a click outside closes it, and focus goes back to the button -->
  <div class="widget">
    <Popover.Root bind:open>
      <Popover.Trigger>
        {#snippet child({ props })}
          <button
            {...props}
            class="widget-card activity-card"
            id="activity-card"
            title={sparklineTitle(series, dashboard.loadedAt, archiveLeftOut)}
            aria-label="Activity: {series.totalCompleted} tasks completed{archiveLeftOut
              ? ', archived tasks left out'
              : ''}"
          >
            {@render sparkline(series)}
            <Icon name="chevron-down" size={14} />
          </button>
        {/snippet}
      </Popover.Trigger>
      <Popover.ContentStatic role="dialog" aria-label="Activity details">
        {#snippet child({ props })}
          <div {...props} class="insights-panel wide" id="activity-panel">{@render details()}</div>
        {/snippet}
      </Popover.ContentStatic>
    </Popover.Root>
  </div>
{/if}

{#snippet details()}
  <div class="panel-heading activity-heading">
    <!-- Just "Activity" (T-263): the period label beside it names the period, and each chart heading its bar
               size; "per {unitLabel}" here read as the period ("per 3 hours" on All time) -->
    <span id="activity-title"
      >Activity
      <InfoTip label="activity">
        <p>
          {#if source}
            Every project shown, together, archived tasks included, in a color each. All times are for the chosen
            period.
          {:else}
            The whole project, archived tasks included: the search and filters don't apply here. All times are for the
            chosen period.
          {/if}
        </p>
        <p>
          The pill's chart is the task {source ? 'files’' : 'file’s'} completions, archived tasks left out, so it is the same
          chart every time.
        </p>
        <p>
          <strong>Agents working</strong>: at least one agent at work on a task, from its start until it asked for a
          review or was done. <strong>Agent time</strong> adds up agents working in parallel.
        </p>
        <p>
          <strong>Waiting on you</strong>: nobody working while a task waited for your review or answer.
          <strong>Idle</strong>: nobody working and nothing waiting, for 10 minutes or more, nights included.
        </p>
        <p>
          <strong>Time per task</strong>: its work, every attempt, without its reviews and blocks; tasks done together
          with you are counted apart, as <em>with you</em>.
        </p>
      </InfoTip></span
    >
    <span class="activity-period">
      {#if stepped}
        <button
          class="period-step"
          aria-label="Earlier"
          title="Earlier"
          id="activity-prev"
          onclick={() => stepPeriod(-1)}><Icon name="chevron-left" size={14} /></button
        >
      {/if}
      <span class="period-label" id="activity-period" aria-live="polite">{rangeLabel(range, dashboard.loadedAt)}</span>
      {#if stepped}
        <button
          class="period-step"
          aria-label="Later"
          title="Later"
          id="activity-next"
          disabled={offset >= 0}
          onclick={() => stepPeriod(1)}><Icon name="chevron-right" size={14} /></button
        >
      {/if}
    </span>
    <span class="activity-range" role="group" aria-label="Period">
      {#each ACTIVITY_PRESETS as preset (preset)}
        <button
          class:active={range.preset === preset}
          aria-pressed={range.preset === preset}
          data-range={preset}
          onclick={() => choose(preset)}>{ACTIVITY_PRESET_LABELS[preset]}</button
        >
      {/each}
    </span>
  </div>
  {#if range.preset === 'custom' && range.from !== undefined && range.to !== undefined}
    <div class="activity-custom">
      <label
        >From <input
          type="datetime-local"
          id="activity-from"
          value={toInput(range.from)}
          onchange={(e) => setCustom('from', e.currentTarget.value)}
        /></label
      >
      <label
        >To <input
          type="datetime-local"
          id="activity-to"
          value={toInput(range.to)}
          onchange={(e) => setCustom('to', e.currentTarget.value)}
        /></label
      >
    </div>
  {/if}
  {#if detail}
    <ActivityDeepDive series={detail} period={phrase} {use} {workingNow} {onopen} {group} />
  {/if}
{/snippet}

<style>
  /* ATM-1144: from app.css. The Activity panel's heading: the title, ‹ the period ›, then the period picker (its
     segmented .activity-range is the Progress tab's and the overview's too, in app.css) */
  .activity-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-6);
    flex-wrap: wrap;
  }
  .activity-custom {
    display: flex;
    gap: var(--space-6);
    margin: calc(-1 * var(--space-2)) 0 var(--space-6);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .activity-custom input {
    margin-left: var(--space-3);
    font: inherit;
    color: var(--text);
    background: var(--surface2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-3);
    color-scheme: light dark;
  }
  /* ‹ Yesterday › */
  .activity-period {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    margin-left: auto;
    text-transform: none;
    letter-spacing: 0;
  }
  /* Its weight is the heading's spans' (.panel-heading span, app.css), as it always drew: app.css's 600 here lost to
     that rule */
  .period-label {
    min-width: 96px;
    text-align: center;
    font-size: var(--text-sm);
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  .period-step {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    cursor: pointer;
  }
  .period-step:hover:not(:disabled) {
    background: var(--surface2);
    color: var(--text);
  }
  .period-step:disabled {
    opacity: 0.3;
    cursor: default;
  }
</style>
