<script lang="ts">
  import type { ReviewPage } from '$generated/api';
  import type { TaskLinks } from '../compmd';
  import CompMd from '../documents/CompMd.svelte';
  import type { DocumentRef } from '../documents';
  import Dialog from '../ui/Dialog.svelte';
  import { shrinkTransform } from '../ui/shrink';
  import type { FileTotals, RoundNote } from './page';
  import RoundNoteCard from './RoundNoteCard.svelte';

  let {
    open,
    onclose,
    page,
    fileCount,
    totals,
    shownNote = null,
    tasks,
    readText,
    onopen,
  }: {
    open: boolean;
    onclose: () => void;
    page: ReviewPage;
    fileCount: number;
    totals: FileTotals;
    shownNote?: RoundNote | null;
    tasks?: TaskLinks;
    readText?: (path: string) => Promise<string | null>;
    onopen: (ref: DocumentRef) => void;
  } = $props();

  const review = $derived(page.review);
  const title = $derived(review.number ? `${review.reference} ${review.title}` : review.title);
  const roundNoteShown = $derived(shownNote && shownNote.note !== page.summary.trimEnd() ? shownNote : null);

  const SHRINK_MS = 240;
  let shrinking = false;

  function shrinkIntoPill() {
    if (shrinking) return;
    const panel = document.getElementById('review-about-panel');
    const pill = document.getElementById('review-about-open');
    const still = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (!panel?.animate || !pill || still) return onclose();
    shrinking = true;
    const timing: KeyframeAnimationOptions = {
      duration: SHRINK_MS,
      easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
      fill: 'forwards',
    };
    const dim = document
      .getElementById('review-about-overlay')
      ?.animate([{}, { backgroundColor: 'transparent' }], timing);
    const shrink = panel.animate(
      [{}, { transform: shrinkTransform(panel.getBoundingClientRect(), pill.getBoundingClientRect()), opacity: 0.3 }],
      timing,
    );
    const done = () => {
      shrinking = false;
      onclose();
      requestAnimationFrame(() => {
        shrink.cancel();
        dim?.cancel();
      });
    };
    shrink.finished.then(done, done);
  }
</script>

<Dialog id="review-about" {title} {open} onclose={shrinkIntoPill}>
  <div class="review-about-text" id="review-about-text">
    {#if page.summary.trim()}<CompMd text={page.summary} {onopen} {tasks} {readText} />{:else}<p class="review-empty">
        No description.
      </p>{/if}
  </div>
  {#if roundNoteShown}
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
  <p class="review-facts" id="review-facts">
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
</Dialog>

<style>
  :global(.detail-panel.review-about) {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    width: 66vw;
    max-width: none;
  }
  :global(.detail-panel.review-about > h3) {
    margin-bottom: 0;
    overflow-wrap: anywhere;
  }
  .review-about-text :global(.compmd) {
    line-height: 1.6;
  }
  .review-facts {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .review-branch {
    font-family: var(--font-mono);
  }
  .review-empty {
    margin: 0;
    color: var(--text-muted);
  }
  .added {
    color: var(--green);
  }
  .removed {
    color: var(--red);
  }
</style>
