<script lang="ts">
  import type { Snippet } from 'svelte';
  import ChainBox from './ChainBox.svelte';
  import { filterChains, inDocumentOrder, placeAmong, type ChainFilter, type FilePlace } from './page';
  import type { ThreadFolds } from './thread-folds.svelte';
  import type { GoneText, PlacedChain } from './types';

  let {
    chains,
    files = [],
    filter = 'all',
    startingAt = null,
    newThread,
    onwhere,
    onreply,
    onresolve,
    folds,
    you = '',
    onround,
  }: {
    chains: PlacedChain[];
    onround?: (round: number) => void;
    files?: readonly string[];
    startingAt?: FilePlace | null;
    newThread?: Snippet;
    folds?: ThreadFolds;
    you?: string;
    filter?: ChainFilter;
    onwhere: (chain: PlacedChain) => void;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
  } = $props();

  const onFiles = $derived(chains.filter((c) => !!c.anchor.path));
  const listed = $derived(inDocumentOrder(filterChains(onFiles, filter), files));
  const newAt = $derived(startingAt && newThread ? placeAmong(listed, startingAt, files) : -1);
  const asMade = (c: PlacedChain) => ({
    ...c,
    anchor: { ...c.anchor, lines: c.placed ?? c.drifted?.lines ?? c.anchor.lines },
  });
  const goneOf = (c: PlacedChain): GoneText | null => {
    const origin = c.drifted;
    if (!origin || !c.placed) return null;
    return {
      round: origin.round,
      lines: origin.lines,
      outdatedBy: c.outdated_by ?? null,
      onopen: () => onround?.(origin.round),
    };
  };
</script>

<section class="review-comments" id="review-comments" aria-label="Comments">
  <h2 class="review-comments-title">Comments</h2>
  {#if !listed.length && newAt < 0}
    <p class="review-empty">
      {filter === 'all'
        ? 'No comments on the files yet.'
        : filter === 'open'
          ? 'Nothing open on the files.'
          : 'Nothing resolved on the files yet.'}
    </p>
  {/if}
  {#each listed as chain, i (chain.id)}
    {#if i === newAt}{@render newThread?.()}{/if}
    <ChainBox
      chain={asMade(chain)}
      detailed
      gone={goneOf(chain)}
      {onreply}
      {onresolve}
      onwhere={() => onwhere(chain)}
      {folds}
      {you}
    />
  {/each}
  {#if newAt >= 0 && newAt === listed.length}{@render newThread?.()}{/if}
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
  .review-empty {
    margin: 0;
    color: var(--text-muted);
  }
</style>
