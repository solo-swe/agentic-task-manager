<script lang="ts">
  import ChainBox from './ChainBox.svelte';
  import { filterChains, type ChainFilter } from './page';
  import type { ThreadFolds } from './thread-folds.svelte';
  import type { PlacedChain } from './types';

  // A review page's chains on its files (ATM-745, from ReviewPage; in its threads since ATM-1136): all of them, the
  // open ones or the resolved ones, as the toggle by the Conversation heading says (CR-487 c12), each where it was made
  // (a drifted one at its own lines), with a link there. The review's own are the conversation's, above it (CR-487 c2:
  // never listed twice)
  let {
    chains,
    filter = 'all',
    onwhere,
    onreply,
    onresolve,
    folds,
    you = '',
  }: {
    /** The review's chains, the reader's drafts among them: those on its files are listed */
    chains: PlacedChain[];
    /** Which threads are collapsed (ATM-1137): the review's */
    folds?: ThreadFolds;
    /** The reader, for whether a thread waits on them */
    you?: string;
    /** Which are listed: the page's */
    filter?: ChainFilter;
    /** A chain's link to where it was made: its file's diff */
    onwhere: (chain: PlacedChain) => void;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
  } = $props();

  const onFiles = $derived(chains.filter((c) => !!c.anchor.path));
  const listed = $derived(filterChains(onFiles, filter));
  /** A chain as the tab shows it: where it was made (a drifted one at its own lines) */
  const asMade = (c: PlacedChain) => ({
    ...c,
    anchor: { ...c.anchor, lines: c.placed ?? c.drifted?.lines ?? c.anchor.lines },
  });
</script>

<section class="review-comments" id="review-comments" aria-label="Comments">
  <h2 class="review-comments-title">Comments</h2>
  {#if !listed.length}
    <p class="review-empty">
      {filter === 'all'
        ? 'No comments on the files yet.'
        : filter === 'open'
          ? 'Nothing open on the files.'
          : 'Nothing resolved on the files yet.'}
    </p>
  {/if}
  {#each listed as chain (chain.id)}
    <ChainBox chain={asMade(chain)} detailed {onreply} {onresolve} onwhere={() => onwhere(chain)} {folds} {you} />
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
  .review-empty {
    margin: 0;
    color: var(--text-muted);
  }
</style>
