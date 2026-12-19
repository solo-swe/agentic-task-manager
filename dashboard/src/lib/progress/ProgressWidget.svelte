<script lang="ts">
  import { Popover } from 'bits-ui';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { BACKLOG } from '../filters';
  import { fromServed, type SprintForecast } from '../forecast';
  import { formatWhen } from '../format';
  import { notDone, RESOLUTION_LABELS } from '../relations';
  import { currentAddress, navigate } from '../navigation';
  import { dashboard } from '../state.svelte';
  import { withTask } from '../routes';
  import { withView } from '../tabs';
  import { progressOf } from '../stats';
  import { kindStyle, phaseColor, typeStyle } from '../theme';
  import { kindOf, statusLabel as vocabStatusLabel } from '../vocab';
  import Icon from '../ui/Icon.svelte';
  import Ring from '../ui/Ring.svelte';

  // Compact: a progress bar. Click: overall completion, the status split, and completion per sprint and type. atm's
  // figures (ATM-722), archived tasks counted as what they are. As the user's customization has the pills (ATM-906,
  // §5.3): hidden, basic (the ring and the share as plain information, its tooltip saying what it is) or advanced (a
  // button that opens the details). Hidden too with Progress off (ATM-964)
  const pills = $derived(featureOn(customization.value, 'progress') ? customization.value.pills : 'hidden');
  const p = $derived(progressOf(dashboard.stats?.progress));
  const pct = $derived(Math.round(p.overall.ratio * 100));
  let open = $state(false);
  // The popover's "Not done" counts the archived tasks' resolutions: it needs them loaded
  $effect(() => {
    if (open && dashboard.archivedCount > 0) dashboard.loader.wantArchive();
  });
  const archivedNote = $derived(p.archived ? ` (${p.archived} archived)` : '');
  const capitalize = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
  const statusStyle = (status: string) => kindStyle(kindOf(dashboard.vocab, status));
  const statusLabel = (status: string) => vocabStatusLabel(dashboard.vocab, status);

  // By sprint (T-243, SR-7.4): a ring for each sprint not closed, and the backlog; the closed ones, which would be a row
  // of full rings, are one chip (✓ 12 closed) that opens the Progress tab on the last of them.
  const source = $derived(dashboard.archiveLoaded ? dashboard.history : dashboard.tasks);
  // The finished tasks that weren't done, by resolution (SR-2.8)
  const ended = $derived(notDone(source));
  const rows = $derived(fromServed(dashboard.stats?.forecast, dashboard.sprints).sprints);
  const openRows = $derived(rows.filter((r) => r.sprint?.state !== 'closed'));
  const closedRows = $derived(rows.filter((r) => r.sprint?.state === 'closed'));
  const closedTitle = $derived.by(() => {
    const when = Math.max(...closedRows.map((r) => Date.parse(r.sprint?.end ?? '') || (r.completedAt ?? -Infinity)));
    return (
      `${closedRows.length === 1 ? closedRows[0].key : `${closedRows.length} sprints`}: closed` +
      `${Number.isFinite(when) ? `, the last on ${formatWhen(when, Date.now())}` : ''} · open on the Progress tab`
    );
  });
  const ratio = (r: SprintForecast) => (r.total ? r.done / r.total : r.skipped ? 1 : 0);
  const ringColor = (key: string) => {
    const index = dashboard.sprints.sprints.findIndex((s) => s.id === key);
    return index < 0 ? 'var(--text-muted)' : phaseColor(index);
  };
  const rowLabel = (key: string) => (key === BACKLOG ? 'Backlog' : key);
  // Its Go to's and rings go first, then set the filters or the sprint shown (CR-269): a frozen tab decides by the page
  // (lib/frozen.ts), and in a new tab they are set there
  function openSprint(key: string) {
    dashboard.selectTab('progress');
    dashboard.view.progressSprint = key;
    open = false;
  }

  // Go to: the Progress tab, and the Kanban filtered to the statuses that need a look
  const countOfKind = (kind: string) =>
    p.byStatus.filter((s) => kindOf(dashboard.vocab, s.status) === kind).reduce((n, s) => n + s.count, 0);
  const GO_TO = [
    { kind: 'review', label: 'In review' },
    { kind: 'blocked', label: 'Blocked' },
    { kind: 'active', label: 'In progress' },
  ] as const;
  /** The Board on those statuses, every sprint, nothing else: an address (ATM-894), so the link carries its filter, to
   * a new tab too */
  const statusesHref = (statuses: string[]) =>
    dashboard.statusesAddress(withView(withTask(currentAddress(), null), 'kanban'), statuses);
  function showStatuses(e: MouseEvent, statuses: string[]) {
    open = false;
    if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    if (dashboard.route.page === 'project') {
      navigate(statusesHref(statuses));
      return;
    }
    // All projects' filters aren't in the address: set in place, as before
    dashboard.selectTab('kanban');
    dashboard.view.clearFilters();
    for (const status of statuses) dashboard.view.toggleFilter('status', status);
  }
  const statusesOfKind = (kind: string) => dashboard.vocab.statuses.filter((s) => s.kind === kind).map((s) => s.id);
</script>

{#snippet ring()}
  <span class="widget-body">
    <!-- A small ring like the panel's, without its built-in label: the number sits beside it -->
    <svg class="mini-ring" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true">
      <circle cx="10" cy="10" r="8" fill="none" stroke="var(--surface2)" stroke-width="3" />
      {#if p.overall.ratio > 0}
        <circle
          cx="10"
          cy="10"
          r="8"
          fill="none"
          stroke="var(--green)"
          stroke-width="3"
          stroke-linecap="round"
          stroke-dasharray="{p.overall.ratio * 2 * Math.PI * 8} {2 * Math.PI * 8}"
          transform="rotate(-90 10 10)"
        />
      {/if}
    </svg>
    <span class="number">{pct}%</span>
  </span>
{/snippet}

{#if pills === 'basic'}
  <div class="widget">
    <span
      class="widget-card progress-card widget-basic"
      id="progress-card"
      role="img"
      title="Progress: {p.overall.done} of {p.overall.total} tasks done{archivedNote}"
      aria-label="Progress {pct}%, {p.overall.done} of {p.overall.total} tasks done">{@render ring()}</span
    >
  </div>
{:else if pills === 'advanced'}
  <!-- A Bits UI popover (ATM-745): Escape or a click outside closes it, and focus goes back to the button -->
  <div class="widget">
    <Popover.Root bind:open>
      <Popover.Trigger>
        {#snippet child({ props })}
          <button
            {...props}
            class="widget-card progress-card"
            id="progress-card"
            title="Progress: {p.overall.done} of {p.overall.total} tasks done{archivedNote} · click for details"
            aria-label="Progress {pct}%, {p.overall.done} of {p.overall.total} tasks done"
          >
            {@render ring()}
            <Icon name="chevron-down" size={14} />
          </button>
        {/snippet}
      </Popover.Trigger>
      <Popover.ContentStatic role="dialog" aria-label="Progress details">
        {#snippet child({ props })}
          <div {...props} class="insights-panel" id="progress-panel">{@render details()}</div>
        {/snippet}
      </Popover.ContentStatic>
    </Popover.Root>
  </div>
{/if}

{#snippet details()}
  <div class="panel-heading">Progress</div>
  <div class="insights-hero">
    <Ring
      ratio={p.overall.ratio}
      color="var(--green)"
      size={132}
      stroke={12}
      label="All tasks"
      skipped={p.overall.skipped}
      total={p.overall.total}
    />
    <div class="insights-hero-text">
      <div class="insights-title">
        {p.overall.done} of {p.overall.total} tasks done{#if p.archived}<span class="skipped-note" id="overall-archived"
            >&nbsp;· {p.archived} archived</span
          >{/if}{#if p.overall.skipped}<span class="skipped-note" id="overall-skipped"
            >&nbsp;· {p.overall.skipped} skipped</span
          >{/if}
      </div>
      <!-- Status split: a stacked bar (part of a whole), labeled in the legend -->
      <div class="status-bar" aria-hidden="true">
        {#each p.byStatus as s (s.status)}
          <span
            style="flex:{s.count};background:{statusStyle(s.status).color}"
            title="{statusLabel(s.status)}: {s.count}"
          ></span>
        {/each}
      </div>
      <!-- Each status opens the Kanban filtered to it -->
      <ul class="status-legend">
        {#each p.byStatus as s (s.status)}
          <li>
            <a
              class="status-legend-link"
              data-status={s.status}
              href={statusesHref([s.status])}
              title="Show {statusLabel(s.status)} tasks on the Kanban"
              onclick={(e) => showStatuses(e, [s.status])}
              ><span class="legend-dot" style="background:{statusStyle(s.status).color}"></span>{statusLabel(
                s.status,
              )}<strong>{s.count}</strong></a
            >
          </li>
        {/each}
      </ul>
      {#if ended.length}
        <!-- Finished without being done, apart from done (SR-2.8): won't do, obsolete, duplicate -->
        <p class="skipped-note" id="progress-not-done">
          Not done: {ended.map((e) => `${e.count} ${RESOLUTION_LABELS[e.resolution] ?? e.resolution}`).join(' · ')}
        </p>
      {/if}
    </div>
  </div>

  <div class="insights-section ring-group" id="progress-by-sprint">
    <div class="ring-group-head"><div class="menu-label">By sprint</div></div>
    {#if openRows.length}
      <div class="ring-grid">
        {#each openRows as r (r.key)}
          <button
            class="ring-cell ring-cell-button"
            data-sprint={r.key}
            title="{rowLabel(r.key)}: {r.done} of {r.total} done{r.skipped
              ? `, ${r.skipped} skipped`
              : ''} · open on the Progress tab"
            onclick={() => openSprint(r.key)}
          >
            <Ring
              ratio={ratio(r)}
              color={ringColor(r.key)}
              label={rowLabel(r.key)}
              skipped={r.skipped}
              total={r.total}
            />
            <span class="ring-label">{rowLabel(r.key)}</span>
            <span class="ring-count">{r.done}/{r.total}</span>
          </button>
        {/each}
      </div>
    {/if}
    {#if closedRows.length}
      <div class="finished-chips" id="progress-closed-chips">
        <button class="finished-chip" title={closedTitle} onclick={() => openSprint(closedRows.at(-1)!.key)}
          >✓ {closedRows.length === 1 ? closedRows[0].key : `${closedRows.length} closed`}</button
        >
      </div>
    {/if}
  </div>

  <!-- By type: one stacked bar of all tasks, a segment per type, its done part solid and the rest faint -->
  <div class="insights-section" id="progress-by-type">
    <div class="menu-label">By type</div>
    <div class="status-bar" aria-hidden="true">
      {#each p.byType as s (s.key)}
        {@const color = typeStyle(s.key).color}
        <span
          class="type-bar-segment"
          style:flex={s.total}
          title="{capitalize(s.label)}: {s.done} of {s.total} done"
          style:background="color-mix(in srgb, {color} 28%, transparent)"
          ><span class="type-bar-done" style:width="{s.total ? (s.done / s.total) * 100 : 0}%" style:background={color}
          ></span></span
        >
      {/each}
    </div>
    <ul class="status-legend">
      {#each p.byType as s (s.key)}
        <li data-type={s.key}>
          <span class="legend-dot" style="background:{typeStyle(s.key).color}"></span>{capitalize(s.label)}
          <strong>{s.done}/{s.total}</strong>
        </li>
      {/each}
    </ul>
  </div>

  <div class="insights-section progress-go-to" id="progress-go-to">
    <div class="menu-label">Go to</div>
    <div class="go-to-links">
      <button
        class="go-to-link"
        data-go="progress"
        onclick={() => {
          dashboard.selectTab('progress');
          open = false;
        }}>Progress tab</button
      >
      {#each GO_TO as item (item.kind)}
        {#if countOfKind(item.kind) === 0}
          <button class="go-to-link" data-go={item.kind} disabled>{item.label} (0)</button>
        {:else}
          <a
            class="go-to-link"
            data-go={item.kind}
            href={statusesHref(statusesOfKind(item.kind))}
            onclick={(e) => showStatuses(e, statusesOfKind(item.kind))}>{item.label} ({countOfKind(item.kind)})</a
          >
        {/if}
      {/each}
    </div>
  </div>
{/snippet}

<style>
  /* ATM-1144: from app.css */
  .progress-card .number {
    font-size: var(--text-md);
    font-weight: 700;
    color: var(--green);
  }
  .insights-hero {
    display: flex;
    align-items: center;
    gap: var(--space-9);
  }
  .insights-hero-text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
  .insights-title {
    font-size: var(--text-xl);
    font-weight: 600;
  }
  .insights-section {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
  .ring-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: var(--space-4);
  }
  /* Each group of rings is one card, like the Activity charts (.dive-chart): theme tokens only */
  .ring-group {
    background: color-mix(in srgb, var(--surface2) 60%, transparent);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: var(--space-5) var(--space-6) var(--space-4);
  }
  .ring-group-head {
    display: flex;
    align-items: center;
    font-size: var(--text-sm);
  }
  /* The popover's links (T-243): a ring opens the Progress tab on its sprint, a status the Kanban filtered to it; Go to
     does either. A closed sprint's chip is .finished-chip, shared with the List (app.css) */
  .ring-cell-button,
  .status-legend-link,
  .go-to-link {
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius-lg);
    color: inherit;
    font: inherit;
    cursor: pointer;
    /* Some are links (ATM-894: an address, for ⌘-click): drawn as the buttons beside them */
    text-decoration: none;
  }
  .status-legend-link {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: 0;
  }
  .ring-cell-button:hover,
  .go-to-link:hover:enabled,
  a.go-to-link:hover {
    border-color: var(--accent);
  }
  .status-legend-link:hover {
    color: var(--text);
  }
  .finished-chips,
  .go-to-links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  .go-to-link {
    background: var(--surface2);
    border-color: var(--border);
    padding: var(--space-1) var(--space-4);
    font-size: var(--text-sm);
    color: var(--text);
  }
  .go-to-link:disabled {
    color: var(--text-muted);
    cursor: default;
  }
  /* By type: one stacked bar (.status-bar); each segment's done part solid, the rest faint */
  .type-bar-segment {
    min-width: 4px;
    overflow: hidden;
  }
  .type-bar-done {
    display: block;
    height: 100%;
  }
  .ring-cell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-2) var(--space-2) var(--space-1);
  }
  .ring-count {
    font-size: var(--text-xs);
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
