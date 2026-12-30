<script lang="ts">
  import { appTabs } from '../../app-tabs.svelte';
  import { dashboard } from '../../state.svelte';
  import { pageQueue, queueWalk } from './queue.svelte';

  $effect(() => queueWalk.follow(appTabs.active, dashboard.address));

  const stop = $derived(queueWalk.stop);
  const total = $derived(
    queueWalk.passed.length + pageQueue().filter((q) => !queueWalk.passed.includes(q.address)).length,
  );
  const project = $derived(stop ? (dashboard.nameOf(stop.project) ?? stop.project) : '');
</script>

<!-- Queue mode's controls (ATM-1418, docs/zoom-shell-design.md §5): at the sub-title bar's right end, in Needs you's
     place (ATM-1411), the stop shown and what to do with it -->
{#if stop}
  <div class="queue-bar" id="queue-bar" role="region" aria-label="Needs you">
    <span class="queue-where" title="{project}: {stop.label}"
      ><span class="queue-count">{queueWalk.passed.length + 1} of {total}</span>
      <span class="queue-project">{project}</span>
      <span class="queue-label" id="queue-label">{stop.label}</span></span
    >
    <button class="queue-button primary" id="queue-done" onclick={() => queueWalk.pass()}>Done, next</button>
    <button class="queue-button" id="queue-skip" onclick={() => queueWalk.pass()}>Skip</button>
    <button class="queue-button" id="queue-leave" onclick={() => queueWalk.leave()}>Leave</button>
  </div>
{/if}

<style>
  .queue-bar {
    align-items: center;
    display: flex;
    gap: var(--space-2);
    min-width: 0;
  }
  .queue-where {
    align-items: baseline;
    display: flex;
    font-size: var(--text-xs);
    gap: var(--space-2);
    max-width: 40ch;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .queue-count,
  .queue-project {
    color: var(--text-muted);
    flex: none;
  }
  .queue-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .queue-button {
    background: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text);
    cursor: pointer;
    flex: none;
    font: inherit;
    font-size: var(--text-xs);
    padding: 0 var(--space-4);
  }
  .queue-button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }
</style>
