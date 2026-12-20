<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { TaskLinks } from '../compmd';
  import CompMd from '../documents/CompMd.svelte';
  import type { DocumentRef } from '../documents';
  import Icon from '../ui/Icon.svelte';
  import ChainBox from './ChainBox.svelte';
  import ComposerActions from './ComposerActions.svelte';
  import type { DraftActions } from './drafts';
  import { focusOnShow } from './focus';
  import { getPref, setPref } from '../prefs';
  import ChainFilterToggle from './ChainFilterToggle.svelte';
  import { filterChains, reviewChains, type ChainFilter, type FileTotals, type RoundNote } from './page';
  import RoundNoteCard from './RoundNoteCard.svelte';
  import type { ThreadFolds } from './thread-folds.svelte';
  import type { LineSelection, PlacedChain, ReviewPageData } from './types';
  import { forgetUnsent, keepsUnsent, unsent } from './unsent';
  import './review-buttons.css';

  // The top of a review page's threads (ATM-745; docs/review-page-design.md §3, ATM-1136): the description and the
  // shown round's note, read once, then one line of facts (author, who decides, branch, the change's size); then the
  // conversation on the review as a whole, with its comment box, which opens again with what was being typed when it
  // was last left (ATM-883). Its tasks, whose turn it is and the counts are the header's
  let {
    page,
    chains,
    fileCount,
    totals,
    shownNote = null,
    tasks,
    readText,
    busy = false,
    pendingDrafts = 0,
    composing = $bindable(false),
    filter = $bindable('all'),
    onopen,
    oncomment,
    ondrafts,
    onreply,
    onresolve,
    after,
    folds,
  }: {
    page: ReviewPageData;
    /** Which threads are collapsed (ATM-1137): the review's */
    folds?: ThreadFolds;
    /** The review's chains, the reader's drafts among them */
    chains: PlacedChain[];
    /** The round shown's files, and the lines they add and remove */
    fileCount: number;
    totals: FileTotals;
    /** The round shown's own note (ATM-1115): what it changed. None for a live review's working copy */
    shownNote?: RoundNote | null;
    /** What a task's key opens (ATM-593) */
    tasks?: TaskLinks;
    /** A file of the project as text, for the description's own frontmatter (ATM-1102) */
    readText?: (path: string) => Promise<string | null>;
    busy?: boolean;
    /** The reader's drafts: with some, the box adds to them first (ATM-612) */
    pendingDrafts?: number;
    /** The comment box open: the page's */
    composing?: boolean;
    /** Which threads the panel shows, the conversation's and the files' (CR-487 c12): the page's */
    filter?: ChainFilter;
    /** A link in the description to a document of the project (ATM-586) */
    onopen: (ref: DocumentRef) => void;
    /** A comment on the review sent; why it wasn't saved, if it wasn't (its box keeps it) */
    oncomment: (comment: {
      path: string | null;
      picked: LineSelection | null;
      body: string;
    }) => Promise<string | null> | void;
    /** Keeping it as a draft instead (ATM-612) */
    ondrafts?: Pick<DraftActions, 'comment'>;
    onreply: (to: string, body: string) => void;
    onresolve: (comment: string, resolved: boolean) => void;
    /** What follows the conversation under the same sticky heading: the page's comments on its files */
    after?: Snippet;
  } = $props();

  const review = $derived(page.review);
  const onTheReview = $derived(reviewChains(chains));
  const shownOnTheReview = $derived(filterChains(onTheReview, filter));
  // The About box folded to the description's first three lines (CR-487 c1, c18), as the reader last left it on any
  // review
  let aboutFolded = $state(getPref('reviewAboutFolded', false));
  function toggleAbout() {
    aboutFolded = !aboutFolded;
    setPref('reviewAboutFolded', aboutFolded);
  }
  /** The shown round's note, unless it is the description itself (round 1's, unchanged) */
  const roundNoteShown = $derived(shownNote && shownNote.note !== page.summary.trimEnd() ? shownNote : null);

  // A chain on the review as a whole: kept, with what was written, until the page says it is saved; open again with
  // what was being typed when it was last left (ATM-883)
  let draft = $state(unsent('review-comment')?.text ?? '');
  let refused = $state<string | null>(null);
  const boxPlace = () => ({ kind: 'comment' as const, path: null, picked: null });
  function closeComment() {
    forgetUnsent('review-comment');
    composing = false;
    draft = '';
  }
  /** Sent at once, or kept as a draft (`asDraft`, ATM-612) */
  async function saveComment(asDraft = false) {
    const body = draft.trim();
    if (!body) return;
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

<div class="review-overview">
  <section class="review-card review-summary" class:folded={aboutFolded} id="review-about" aria-label="Description">
    <h2 class="review-card-title">
      <button
        class="review-about-toggle"
        id="review-about-toggle"
        aria-expanded={!aboutFolded}
        title={aboutFolded ? 'Show the whole description' : 'Fold the description to three lines'}
        onclick={toggleAbout}><Icon name={aboutFolded ? 'chevron-right' : 'chevron-down'} size={12} /> About</button
      >
    </h2>
    <!-- Folded, the description's first three lines under the heading, cut off at the third -->
    <div class="review-about-text" class:clamped={aboutFolded} id="review-about-text">
      {#if page.summary.trim()}<CompMd text={page.summary} {onopen} {tasks} {readText} />{:else}<p class="review-empty">
          No description.
        </p>{/if}
    </div>
    {#if roundNoteShown && !aboutFolded}
      <!-- The round shown's own note, folded (ATM-1115): what this round changed -->
      <RoundNoteCard
        id="review-round-note"
        note={roundNoteShown}
        label="Round {roundNoteShown.round}'s note"
        {onopen}
        {tasks}
        {readText}
      />
    {/if}
    <!-- The facts, one line, read once (§3) -->
    <p class="review-facts" id="review-facts" hidden={aboutFolded}>
      <span>{review.author ?? 'nobody yet'}</span> ·
      <span>decided by {review.reviewers.length ? review.reviewers.join(', ') : 'anyone but its author'}</span>
      {#if page.branch}· <span class="review-branch">{page.branch}</span>{/if}
      ·
      <span
        >{fileCount}
        {fileCount === 1 ? 'file' : 'files'}, <span class="added">+{totals.added}</span>
        <span class="removed">−{totals.removed}</span></span
      >
    </p>
  </section>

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
            {@attach keepsUnsent('review-comment', focusOnShow, boxPlace)}></textarea>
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
  /* The facts, one line under the description (§3) */
  .review-facts {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .review-branch {
    font-family: 'SF Mono', Menlo, Consolas, monospace;
  }
  .review-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    padding: var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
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
    top: 0;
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
  .review-summary.folded {
    padding-block: var(--space-4);
  }
  .review-about-toggle {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    letter-spacing: inherit;
    text-transform: inherit;
    cursor: pointer;
  }
  .review-about-toggle:hover {
    color: var(--text);
  }
  /* Three lines of the description, its blocks' spacing taken out so they are three lines of text. The height holds
     them to three where the clamp can't (Markdown's wrapper is a formatting context of its own); the clamp adds the
     ellipsis where it can */
  .review-about-text.clamped {
    display: -webkit-box;
    overflow: hidden;
    line-height: 1.6;
    max-height: calc(3 * 1.6em);
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }
  .review-about-text.clamped :global(*) {
    margin-block: 0;
    font-size: inherit;
    line-height: inherit;
  }
  .review-summary :global(.compmd) {
    line-height: 1.6;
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
  .added {
    color: var(--green);
  }
  .removed {
    color: var(--red);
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
