<script lang="ts">
  import { isOpen, isResolved, type ChainFilter } from './page';
  import type { PlacedChain } from './types';

  // Which of a review's threads its panel shows (CR-487 c12: beside the Conversation heading, for the conversation and
  // the comments on the files alike): all, the open ones or the resolved ones, each counted
  let {
    chains,
    filter = $bindable('all'),
  }: {
    /** The review's chains, the reader's drafts among them: those the counts are of */
    chains: PlacedChain[];
    filter?: ChainFilter;
  } = $props();

  const counts = $derived<Record<ChainFilter, number>>({
    all: chains.length,
    open: chains.filter(isOpen).length,
    resolved: chains.filter((c) => isResolved(c)).length,
  });
</script>

<div class="review-filter" role="group" aria-label="Show">
  {#each [['all', 'All'], ['open', 'Open'], ['resolved', 'Resolved']] as const as [id, label] (id)}
    <button aria-pressed={filter === id} data-filter={id} onclick={() => (filter = id)}
      >{label} <span class="review-count">{counts[id]}</span></button
    >
  {/each}
</div>

<style>
  .review-filter {
    display: inline-flex;
    padding: var(--space-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
  }
  .review-filter button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    min-width: 28px;
    height: 22px;
    padding: 0 var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-xs);
    white-space: nowrap;
    cursor: pointer;
  }
  .review-filter button:hover {
    color: var(--text);
  }
  .review-filter button[aria-pressed='true'] {
    background: var(--surface2);
    color: var(--text);
    box-shadow: 0 1px 2px color-mix(in srgb, var(--overlay) 25%, transparent);
  }
  .review-count {
    min-width: var(--space-8);
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background: var(--surface2);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    text-align: center;
  }
</style>
