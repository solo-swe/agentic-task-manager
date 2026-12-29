<script lang="ts">
  import { dashboard } from '../../state.svelte';
  import { pageQueue, queueWalk } from './queue.svelte';

  const stop = $derived(queueWalk.stop);
  const total = $derived(
    queueWalk.passed.length + pageQueue().filter((q) => !queueWalk.passed.includes(q.address)).length,
  );
  const project = $derived(stop ? (dashboard.nameOf(stop.project) ?? stop.project) : '');
</script>

<!-- Queue mode's bar (ATM-1418, docs/zoom-shell-design.md §5): under the page, the stop shown and what to do with it;
     the project switcher's place, which hides meanwhile -->
{#if stop}
  <div class="queue-bar" id="queue-bar" role="region" aria-label="Needs you">
    <span class="queue-where"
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
    background: var(--surface2);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    bottom: calc(24px + var(--space-6));
    box-shadow: 0 4px 16px color-mix(in srgb, var(--overlay) 40%, transparent);
    display: flex;
    gap: var(--space-3);
    left: 50%;
    max-width: calc(100vw - 2 * var(--space-9));
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-6);
    position: fixed;
    translate: -50% 0;
    z-index: 60;
  }
  .queue-where {
    align-items: baseline;
    display: flex;
    font-size: var(--text-sm);
    gap: var(--space-3);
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
    font-size: var(--text-sm);
    padding: var(--space-2) var(--space-5);
  }
  .queue-button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
</style>
