<script lang="ts">
  import { pageQueue, queueWalk } from './queue.svelte';

  const waiting = $derived(queueWalk.mode === 'pages' ? pageQueue().length : 0);
</script>

<!-- Queue mode's start (ATM-1418, docs/zoom-shell-design.md §5): shown only with something waiting -->
{#if waiting}
  <button
    class="queue-start"
    id="queue-start"
    title="Go through what needs you, one at a time"
    onclick={() => queueWalk.start()}>Needs you · {waiting}</button
  >
{/if}

<style>
  .queue-start {
    background: var(--accent);
    border: none;
    border-radius: var(--radius-pill);
    color: var(--on-accent);
    cursor: pointer;
    flex: none;
    font: inherit;
    font-size: var(--text-xs);
    font-weight: 600;
    margin-left: var(--space-3);
    padding: 0 var(--space-4);
    white-space: nowrap;
  }
</style>
