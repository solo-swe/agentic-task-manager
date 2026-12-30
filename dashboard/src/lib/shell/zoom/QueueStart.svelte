<script lang="ts">
  import { pageQueue, queueWalk } from './queue.svelte';

  const queue = $derived(queueWalk.mode === 'pages' ? pageQueue() : []);
</script>

<!-- Queue mode's start (ATM-1418, docs/zoom-shell-design.md §5): shown only with something waiting, what waits listed
     on hover -->
{#if queue.length}
  <button
    class="queue-start"
    id="queue-start"
    title={['Go through what needs you, one at a time:', ...queue.map((q) => q.label)].join('\n')}
    onclick={() => queueWalk.start()}>Needs you · {queue.length}</button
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
