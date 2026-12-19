<script lang="ts">
  import { dashboard } from '../state.svelte';

  let {
    k,
    onzoom,
    onfit,
    onfitmatches,
    onreset,
    narrowed = false,
    fitted = null,
  }: {
    /** What auto-fit keeps fitted (its button shows pressed); null while auto-fit is off */
    fitted?: 'all' | 'matches' | null;
    k: number;
    onzoom: (factor: number) => void;
    onfit: () => void;
    /** Fit only the tasks the search and filters leave in; given only while that differs from fitting everything
     * (otherwise the button is disabled) */
    onfitmatches?: () => void;
    onreset: () => void;
    /** The search or filters leave some tasks out: offer hiding vs graying them out */
    narrowed?: boolean;
  } = $props();
</script>

<div class="graph-hint">Drag to pan &middot; Ctrl/&#8984; + scroll to zoom</div>
<!-- Groups (T-341): what is shown (filtered out, done), how it is fitted, the zoom -->
<div class="graph-controls graph-toolbar">
  {#if narrowed}
    <span class="graph-group" role="group" aria-label="Tasks outside the filters" id="graph-filtered">
      <span class="graph-group-label">Filtered out</span>
      <span class="graph-seg">
        {#each [['hide', 'Hide'], ['dim', 'Dim']] as [mode, label] (mode)}
          <button
            class:active={dashboard.view.graphFiltered === mode}
            aria-pressed={dashboard.view.graphFiltered === mode}
            data-mode={mode}
            onclick={() => (dashboard.view.graphFiltered = mode as 'hide' | 'dim')}>{label}</button
          >
        {/each}
      </span>
    </span>
  {/if}
  <span class="graph-group">
    <button
      id="graph-dim-done"
      class="graph-toggle"
      class:active={dashboard.view.graphDimDone}
      aria-pressed={dashboard.view.graphDimDone}
      title="Gray out done tasks, whatever the filters"
      onclick={() => (dashboard.view.graphDimDone = !dashboard.view.graphDimDone)}>Dim done</button
    >
  </span>
  <span class="graph-group" role="group" aria-label="Fit">
    <span class="graph-group-label" aria-hidden="true">&#x2922; Fit</span>
    <span class="graph-seg">
      <button id="graph-fit-all" class:active={fitted === 'all'} title="Fit everything (F)" onclick={onfit}>All</button>
      <button
        id="graph-fit-matches"
        class:active={fitted === 'matches'}
        title={onfitmatches
          ? 'Only the tasks that match the search and filters (Shift+F)'
          : 'Only the matching tasks: with filters on and "Dim", fits them without the grayed-out ones'}
        disabled={!onfitmatches}
        onclick={onfitmatches}>Matches</button
      >
    </span>
    <button
      id="graph-auto-fit"
      class="graph-toggle"
      class:active={dashboard.view.graphAutoFit}
      aria-pressed={dashboard.view.graphAutoFit}
      aria-label="Auto-fit"
      title="Auto-fit: keep the graph fitted (All or Matches) as the filters change; panning or zooming turns it off"
      onclick={() => (dashboard.view.graphAutoFit = !dashboard.view.graphAutoFit)}>Auto</button
    >
  </span>
  <span class="graph-group" role="group" aria-label="Zoom">
    <span class="graph-seg graph-zoom">
      <button title="Zoom out (-)" onclick={() => onzoom(1 / 1.25)}>&minus;</button>
      <span class="graph-zoom-level" id="graph-zoom-level">{Math.round(k * 100)}%</span>
      <button title="Zoom in (+)" onclick={() => onzoom(1.25)}>+</button>
    </span>
    <button class="graph-toggle" title="Actual size (0)" onclick={onreset}>1:1</button>
  </span>
</div>

<style>
  /* ATM-1144: from app.css. The toolbar (T-341): groups separated by a rule; a segmented switch for each choice. Its
     frame (.graph-controls, with the disabled look) is the Agents tab's and the Timeline's too, in app.css */
  .graph-toolbar {
    gap: var(--space-2) 0;
    padding: var(--space-2);
    box-shadow: 0 2px 8px color-mix(in srgb, var(--overlay) 25%, transparent);
    /* A narrow panel wraps the groups, right-aligned, instead of running off its left edge */
    flex-wrap: wrap;
    justify-content: flex-end;
    max-width: calc(100% - 20px);
  }
  .graph-hint {
    position: absolute;
    top: 14px;
    left: 12px;
    font-size: var(--text-xs);
    color: var(--text-muted);
    pointer-events: none;
  }
  /* The hint would run under the toolbar: hidden (the toolbar's titles and the help say the same). The container is
     DepGraph's */
  @container graph (max-width: 920px) {
    .graph-hint {
      display: none;
    }
  }
  .graph-group {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-4);
  }
  .graph-group:first-child {
    padding-left: var(--space-2);
  }
  .graph-group:last-child {
    padding-right: 0;
  }
  .graph-group + .graph-group {
    border-left: 1px solid var(--border);
  }
  .graph-group-label {
    font-size: var(--text-xs);
    color: var(--text-muted);
    white-space: nowrap;
  }
  .graph-seg {
    display: inline-flex;
    align-items: center;
    padding: var(--space-1);
    gap: var(--space-1);
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .graph-toolbar button {
    height: 22px;
    min-width: 24px;
    padding: 0 var(--space-4);
    font-size: var(--text-xs);
    color: var(--text-muted);
    border-radius: var(--radius-sm);
    white-space: nowrap;
  }
  .graph-toolbar .graph-seg button.active {
    background: var(--surface2);
    color: var(--text);
    font-weight: 600;
    box-shadow: 0 1px 2px color-mix(in srgb, var(--overlay) 35%, transparent);
  }
  .graph-toolbar .graph-toggle {
    border: 1px solid var(--border);
  }
  .graph-toolbar .graph-toggle.active {
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    color: var(--text);
    font-weight: 600;
  }
  .graph-toolbar .graph-zoom button {
    min-width: 22px;
    padding: 0;
    font-size: var(--text-lg);
    line-height: 1;
  }
  .graph-zoom-level {
    text-align: center;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  /* (app.css had a 44px width and a small size here, which the rule below always overrode) */
  .graph-toolbar .graph-zoom .graph-zoom-level {
    min-width: 38px;
    font-size: var(--text-xs);
  }
</style>
