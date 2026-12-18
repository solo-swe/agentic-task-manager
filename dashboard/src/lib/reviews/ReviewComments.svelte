<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import ChainBox from './ChainBox.svelte';
  import { filterChains, type ChainFilter } from './page';
  import type { PlacedChain } from './types';

  // A review page's Comments tab (ATM-745, from ReviewPage): every chain, the review's own and the files', all of them,
  // the open ones or the resolved ones, each where it was made (a drifted one at its own lines), with a link there
  let {
    chains,
    counts,
    filter = $bindable('all'),
    keepsPlace,
    onwhere,
    onreply,
    onresolve,
  }: {
    /** The review's chains, the reader's drafts among them */
    chains: PlacedChain[];
    counts: Record<ChainFilter, number>;
    /** Which are listed: the page's, so it stays across its tabs */
    filter?: ChainFilter;
    /** Keeps the tab's scroll while it is away (ATM-730) */
    keepsPlace?: Attachment<HTMLElement>;
    /** A chain's link to where it was made: its file's diff, or the Overview for the review's own */
    onwhere: (chain: PlacedChain) => void;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
  } = $props();

  const listed = $derived(filterChains(chains, filter));
  /** A chain as the tab shows it: where it was made (a drifted one at its own lines) */
  const asMade = (c: PlacedChain) => ({
    ...c,
    anchor: { ...c.anchor, lines: c.placed ?? c.drifted?.lines ?? c.anchor.lines },
  });
  const noPlace: Attachment<HTMLElement> = () => {};
</script>

<div class="review-comments" role="tabpanel" aria-labelledby="review-tab-comments" {@attach keepsPlace ?? noPlace}>
  <div class="review-filter" role="group" aria-label="Show">
    {#each [['all', 'All'], ['open', 'Open'], ['resolved', 'Resolved']] as const as [id, label] (id)}
      <button aria-pressed={filter === id} data-filter={id} onclick={() => (filter = id)}
        >{label} <span class="review-count">{counts[id]}</span></button
      >
    {/each}
  </div>
  {#if !listed.length}
    <p class="review-empty">
      {filter === 'all' ? 'No comments yet.' : filter === 'open' ? 'Nothing open.' : 'Nothing resolved yet.'}
    </p>
  {/if}
  {#each listed as chain (chain.id)}
    <ChainBox chain={asMade(chain)} detailed {onreply} {onresolve} onwhere={() => onwhere(chain)} />
  {/each}
</div>

<style>
  .review-comments {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--space-8);
    max-width: 960px;
    width: 100%;
    margin: 0 auto;
    box-sizing: border-box;
  }
  .review-comments :global(.chain) {
    margin-left: 0;
    margin-right: 0;
  }
  .review-filter {
    align-self: flex-start;
    display: inline-flex;
    margin-bottom: var(--space-7);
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
