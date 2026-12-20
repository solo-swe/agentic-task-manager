<script lang="ts">
  import ChainBox from './ChainBox.svelte';
  import { filterChains, isOpen, isResolved, type ChainFilter } from './page';
  import type { PlacedChain } from './types';

  // A review page's chains on its files (ATM-745, from ReviewPage; in its threads since ATM-1136): all of them, the
  // open ones or the resolved ones, each where it was made (a drifted one at its own lines), with a link there. The
  // review's own are the conversation's, above it (CR-487 c2: never listed twice)
  let {
    chains,
    filter = $bindable('all'),
    onwhere,
    onreply,
    onresolve,
  }: {
    /** The review's chains, the reader's drafts among them: those on its files are listed */
    chains: PlacedChain[];
    /** Which are listed: the page's */
    filter?: ChainFilter;
    /** A chain's link to where it was made: its file's diff */
    onwhere: (chain: PlacedChain) => void;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
  } = $props();

  const onFiles = $derived(chains.filter((c) => !!c.anchor.path));
  const counts = $derived<Record<ChainFilter, number>>({
    all: onFiles.length,
    open: onFiles.filter(isOpen).length,
    resolved: onFiles.filter((c) => isResolved(c)).length,
  });
  const listed = $derived(filterChains(onFiles, filter));
  /** A chain as the tab shows it: where it was made (a drifted one at its own lines) */
  const asMade = (c: PlacedChain) => ({
    ...c,
    anchor: { ...c.anchor, lines: c.placed ?? c.drifted?.lines ?? c.anchor.lines },
  });
</script>

<section class="review-comments" id="review-comments" aria-label="Comments">
  <h2 class="review-comments-title">Comments</h2>
  <div class="review-filter" role="group" aria-label="Show">
    {#each [['all', 'All'], ['open', 'Open'], ['resolved', 'Resolved']] as const as [id, label] (id)}
      <button aria-pressed={filter === id} data-filter={id} onclick={() => (filter = id)}
        >{label} <span class="review-count">{counts[id]}</span></button
      >
    {/each}
  </div>
  {#if !listed.length}
    <p class="review-empty">
      {filter === 'all'
        ? 'No comments on the files yet.'
        : filter === 'open'
          ? 'Nothing open.'
          : 'Nothing resolved yet.'}
    </p>
  {/if}
  {#each listed as chain (chain.id)}
    <ChainBox chain={asMade(chain)} detailed {onreply} {onresolve} onwhere={() => onwhere(chain)} />
  {/each}
</section>

<style>
  .review-comments {
    padding: 0 var(--space-6) var(--space-8);
  }
  .review-comments-title {
    margin: 0 0 var(--space-4);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .review-comments :global(.chain) {
    margin-left: 0;
    margin-right: 0;
  }
  .review-filter {
    align-self: flex-start;
    display: inline-flex;
    margin-bottom: var(--space-5);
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
    height: 26px;
    padding: 0 var(--space-5);
    border: none;
    border-radius: var(--radius-sm);
    background: none;
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-sm);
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
  .review-empty {
    margin: 0;
    color: var(--text-muted);
  }
</style>
