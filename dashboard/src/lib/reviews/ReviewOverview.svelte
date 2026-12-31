<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import ChainBox from './ChainBox.svelte';
  import ComposerActions from './ComposerActions.svelte';
  import type { DraftActions } from './drafts';
  import { focusOnShow } from './focus';
  import { keymap } from '../keymap.svelte';
  import { postsComment } from './keys';
  import ChainFilterToggle from './ChainFilterToggle.svelte';
  import { filterChains, reviewChains, type ChainFilter } from './page';
  import type { ThreadFolds } from './thread-folds.svelte';
  import type { ReviewPage } from '$generated/api';
  import type { LineSelection, PlacedChain } from './types';
  import { forgetUnsent, keepsUnsent, unsent } from './unsent';
  import './review-buttons.css';

  let {
    page,
    chains,
    busy = false,
    pendingDrafts = 0,
    composing = $bindable(false),
    filter = $bindable('all'),
    oncomment,
    ondrafts,
    onreply,
    onresolve,
    after,
    folds,
  }: {
    page: ReviewPage;
    folds?: ThreadFolds;
    chains: PlacedChain[];
    busy?: boolean;
    pendingDrafts?: number;
    composing?: boolean;
    filter?: ChainFilter;
    oncomment: (comment: {
      path: string | null;
      picked: LineSelection | null;
      body: string;
    }) => Promise<string | null> | void;
    ondrafts?: Pick<DraftActions, 'comment'>;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
    after?: Snippet;
  } = $props();

  const onTheReview = $derived(reviewChains(chains));
  const shownOnTheReview = $derived(filterChains(onTheReview, filter));

  let draft = $state(unsent('review-comment')?.text ?? '');
  let refused = $state<string | null>(null);
  function closeComment() {
    forgetUnsent('review-comment');
    composing = false;
    draft = '';
  }
  async function saveComment(asDraft = false) {
    const body = draft.trim();
    if (!body || busy) return;
    refused = null;
    const problem =
      asDraft && ondrafts
        ? await ondrafts.comment(null, null, body)
        : await oncomment({ path: null, picked: null, body });
    if (typeof problem === 'string') {
      refused = problem;
      return;
    }
    closeComment();
  }
</script>

<!-- The threads' column holds the comments alone: the review's About is a popup from its title (Hakan, ATM-1456) -->
<div class="review-overview">
  <!-- The heading and its filter stick to the threads' top over the conversation and the comments under it alike
       (CR-487 c14): their box holds both -->
  <div class="review-overview-body">
    <div class="review-conversation-heading" id="review-threads-heading">
      <h2 class="review-card-title" id="review-conversation-title">Conversation</h2>
      {#if folds}
        <!-- Every thread listed collapsed, or expanded (ATM-1137) -->
        <span class="review-fold-all">
          <button
            class="review-button"
            id="review-threads-collapse"
            aria-label="Collapse all threads"
            title="Collapse all threads"
            onclick={() => folds.setAll(filterChains(chains, filter), true)}
            ><Icon name="chevrons-down-up" size={14} /></button
          >
          <button
            class="review-button"
            id="review-threads-expand"
            aria-label="Expand all threads"
            title="Expand all threads"
            onclick={() => folds.setAll(filterChains(chains, filter), false)}
            ><Icon name="chevrons-up-down" size={14} /></button
          >
        </span>
      {/if}
      <ChainFilterToggle {chains} bind:filter />
    </div>
    <section class="review-conversation" id="review-conversation" aria-labelledby="review-conversation-title">
      {#each shownOnTheReview as chain (chain.id)}<ChainBox
          {chain}
          {onreply}
          {onresolve}
          {folds}
          you={page.you}
        />{/each}
      {#if !shownOnTheReview.length && !composing}
        <p class="review-empty">
          {!onTheReview.length
            ? 'No comments on the review as a whole yet.'
            : filter === 'open'
              ? 'Nothing open on the review as a whole.'
              : 'Nothing resolved on the review as a whole yet.'}
        </p>
      {/if}
      {#if composing}
        <form
          class="review-composer"
          onsubmit={(e) => {
            e.preventDefault();
            void saveComment(!!ondrafts && pendingDrafts > 0);
          }}
        >
          <textarea
            id="review-comment-body"
            bind:value={draft}
            rows="4"
            aria-label="Comment"
            placeholder="Leave a comment on the review…"
            {@attach keepsUnsent('review-comment', focusOnShow)}
            onkeydown={(e) => {
              if (postsComment(e, keymap.value)) void saveComment(!!ondrafts && pendingDrafts > 0);
            }}></textarea>
          {#if refused}<p class="review-refused" role="alert">Not saved: {refused}</p>{/if}
          <div class="review-actions">
            <ComposerActions
              buttonClass="review-button"
              ready={!!draft.trim() && !busy}
              drafting={!!ondrafts && pendingDrafts > 0}
              now={() => void saveComment(false)}
              oncancel={closeComment}
              ondraft={ondrafts ? () => void saveComment(true) : undefined}
            />
          </div>
        </form>
      {:else}
        <button class="review-button review-add-comment" onclick={() => (composing = true)}
          ><Icon name="message-square" size={14} /> Comment on the review</button
        >
      {/if}
    </section>
    {@render after?.()}
  </div>
</div>

<style>
  .review-overview {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    padding: var(--space-6);
  }
  .review-card-title {
    margin: 0;
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  /* The conversation, then the comments on the files, one under the other */
  .review-overview-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
  }
  .review-overview-body :global(.review-comments) {
    padding: var(--space-4) 0 var(--space-8);
  }
  /* The Conversation heading and the threads' filter on one line (CR-487 c12), stuck to the threads' top while the
     conversation and the comments scroll under it (c14) */
  .review-conversation-heading {
    position: sticky;
    top: var(--threads-head-height, 0);
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-4);
    margin-inline: calc(-1 * var(--space-6));
    padding: var(--space-3) var(--space-6);
    background: var(--bg);
  }
  .review-fold-all {
    display: inline-flex;
    gap: var(--space-1);
    margin-right: auto;
  }
  .review-fold-all .review-button {
    padding: var(--space-2);
    border-color: transparent;
    background: none;
    color: var(--text-muted);
  }
  .review-fold-all .review-button:hover {
    color: var(--text);
  }
  .review-conversation {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-width: 0;
  }
  .review-conversation :global(.chain) {
    margin-left: 0;
    margin-right: 0;
  }
  .review-add-comment {
    align-self: flex-start;
  }
  .review-composer {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .review-refused {
    margin: 0;
    color: var(--red);
    font-size: var(--text-sm);
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  textarea:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 20%, transparent);
  }
  .review-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-4);
  }
  .review-empty {
    margin: 0;
    color: var(--text-muted);
  }
</style>
