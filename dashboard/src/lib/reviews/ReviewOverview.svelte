<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import type { TaskLinks } from '../compmd';
  import CompMd from '../documents/CompMd.svelte';
  import type { DocumentRef } from '../documents';
  import { formatWhen } from '../format';
  import Icon from '../ui/Icon.svelte';
  import ChainBox from './ChainBox.svelte';
  import ComposerActions from './ComposerActions.svelte';
  import type { DraftActions } from './drafts';
  import { focusOnShow } from './focus';
  import { openTaskLink } from './links';
  import { reviewChains, roundNotes, type FileTotals } from './page';
  import RoundNoteCard from './RoundNoteCard.svelte';
  import type { LineSelection, PlacedChain, ReviewPageData } from './types';
  import { forgetUnsent, keepsUnsent, unsent } from './unsent';
  import './review-buttons.css';

  // A review page's Overview tab (ATM-745, from ReviewPage): who and what across the top (author, reviewers, branch,
  // tasks, changes, comments), the description and the rounds, and beside them the conversation on the review as a
  // whole, with its comment box, which opens again with what was being typed when it was last left (ATM-883)
  let {
    page,
    chains,
    fileCount,
    totals,
    counts,
    tasks,
    taskHref,
    readText,
    busy = false,
    pendingDrafts = 0,
    composing = $bindable(false),
    keepsPlace,
    onopen,
    onshowround,
    oncomment,
    ondrafts,
    onreply,
    onresolve,
  }: {
    page: ReviewPageData;
    /** The review's chains, the reader's drafts among them */
    chains: PlacedChain[];
    /** The round shown's files, and the lines they add and remove */
    fileCount: number;
    totals: FileTotals;
    /** The chains open and resolved */
    counts: { open: number; resolved: number };
    /** What a task's key opens (ATM-593) */
    tasks?: TaskLinks;
    /** A task's address, for its link */
    taskHref?: (key: string) => string;
    /** A file of the project as text, for the description's own frontmatter (ATM-1102) */
    readText?: (path: string) => Promise<string | null>;
    busy?: boolean;
    /** The reader's drafts: with some, the box adds to them first (ATM-612) */
    pendingDrafts?: number;
    /** The comment box open: the page's, so it stays open across its tabs */
    composing?: boolean;
    /** Keeps the tab's scroll while it is away (ATM-730) */
    keepsPlace?: Attachment<HTMLElement>;
    /** A link in the description to a document of the project (ATM-586) */
    onopen: (ref: DocumentRef) => void;
    /** A round's link: the Diffs tab at it */
    onshowround: (round: number) => void;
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
  } = $props();

  const review = $derived(page.review);
  const onTheReview = $derived(reviewChains(chains));
  const notes = $derived(roundNotes(page));
  const when = (at: string) => {
    const ts = Date.parse(at);
    return Number.isNaN(ts) ? at : formatWhen(ts, Date.now());
  };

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
  const noPlace: Attachment<HTMLElement> = () => {};
</script>

<div class="review-overview" role="tabpanel" aria-labelledby="review-tab-overview" {@attach keepsPlace ?? noPlace}>
  <dl class="review-facts">
    <div class="review-fact">
      <dt><Icon name="user" size={13} /> Author</dt>
      <dd>{review.author ?? 'nobody yet'}</dd>
    </div>
    <div class="review-fact">
      <dt><Icon name="circle-check" size={13} /> Decided by</dt>
      <dd>{review.reviewers.length ? review.reviewers.join(', ') : 'anyone but its author'}</dd>
    </div>
    {#if page.branch}
      <div class="review-fact">
        <dt><Icon name="git-branch" size={13} /> Branch</dt>
        <dd class="review-branch">{page.branch}</dd>
      </div>
    {/if}
    {#if review.tasks.length}
      <div class="review-fact">
        <dt><Icon name="list-todo" size={13} /> Tasks</dt>
        <dd>
          {#each review.tasks as task (task)}
            {#if taskHref}<a
                class="review-task"
                href={taskHref(task)}
                data-task={task}
                onclick={(e) => openTaskLink(tasks, e, task)}
                onauxclick={(e) => e.button === 1 && openTaskLink(tasks, e, task)}>{task}</a
              >{:else}<span class="review-task">{task}</span>{/if}
          {/each}
        </dd>
      </div>
    {/if}
    <div class="review-fact">
      <dt><Icon name="file-diff" size={13} /> Changes</dt>
      <dd>
        {fileCount}
        {fileCount === 1 ? 'file' : 'files'}
        <span class="added">+{totals.added}</span>
        <span class="removed">−{totals.removed}</span>
      </dd>
    </div>
    <div class="review-fact">
      <dt><Icon name="message-square" size={13} /> Comments</dt>
      <dd>{counts.open} open · {counts.resolved} resolved</dd>
    </div>
  </dl>

  <div class="review-overview-body">
    <div class="review-main">
      <section class="review-card review-summary" aria-label="Description">
        <h2 class="review-card-title">Description</h2>
        {#if page.summary.trim()}<CompMd text={page.summary} {onopen} {tasks} {readText} />{:else}<p
            class="review-empty"
          >
            No description.
          </p>{/if}
        {#if notes.length}
          <!-- Each round's own note, newest first, folded (ATM-1115) -->
          <div class="review-round-notes" role="list" aria-label="Round notes">
            {#each notes as note (note.round)}
              <div role="listitem">
                <RoundNoteCard
                  {note}
                  label="Round {note.round}"
                  facts="{note.by}{note.at ? ` · ${when(note.at)}` : ''}"
                  {onopen}
                  {tasks}
                  {readText}
                />
              </div>
            {/each}
          </div>
        {/if}
      </section>
      <section class="review-card" aria-label="Rounds">
        <h2 class="review-card-title">Rounds</h2>
        <ol class="review-round-list">
          {#each [...page.rounds].reverse() as r (r.number)}
            <li>
              <button class="review-link" onclick={() => onshowround(r.number)}>Round {r.number}</button>
              <span class="review-round-facts"
                >{r.files.length}
                {r.files.length === 1 ? 'file' : 'files'}{r.submodule ? ` in the submodule ${r.submodule}` : ''} · {r.by}{r.at
                  ? ` · ${when(r.at)}`
                  : ''}</span
              >
              {#if r.number === page.view.round}<span class="review-round-shown">shown</span>{/if}
            </li>
          {/each}
        </ol>
      </section>
    </div>

    <aside class="review-conversation" aria-label="Comments on the review">
      <h2 class="review-card-title">Conversation</h2>
      {#each onTheReview as chain (chain.id)}<ChainBox {chain} {onreply} {onresolve} />{/each}
      {#if !onTheReview.length && !composing}
        <p class="review-empty">No comments on the review as a whole yet.</p>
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
    </aside>
  </div>
</div>

<style>
  .review-overview {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: var(--space-8);
  }
  .review-facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    margin: 0 0 var(--space-8);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--surface);
    overflow: hidden;
  }
  .review-fact {
    padding: var(--space-5) var(--space-7);
  }
  .review-fact + .review-fact {
    border-left: 1px solid var(--border);
  }
  .review-fact dt {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin-bottom: var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.03em;
    text-transform: uppercase;
  }
  .review-fact dd {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-4);
    font-size: var(--text-lg);
  }
  .review-branch {
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-md) !important;
  }
  .review-task {
    padding: 0 var(--space-4);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--accent) 12%, transparent);
    color: var(--accent);
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-sm);
    text-decoration: none;
  }
  .review-overview-body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(300px, 420px);
    gap: var(--space-8);
    align-items: start;
  }
  .review-main {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    min-width: 0;
  }
  .review-card {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    padding: var(--space-7) var(--space-8);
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
  .review-summary :global(.compmd) {
    font-size: var(--text-lg);
    line-height: 1.6;
  }
  .review-round-notes {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    padding-top: var(--space-5);
    border-top: 1px solid var(--border);
  }
  .review-round-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .review-round-list li {
    display: flex;
    align-items: baseline;
    gap: var(--space-5);
  }
  .review-round-facts {
    color: var(--text-muted);
  }
  .review-round-shown {
    padding: 0 var(--space-4);
    border-radius: var(--radius-pill);
    background: var(--surface2);
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .review-conversation {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-width: 0;
  }
  .review-conversation :global(.chain) {
    margin-left: 0;
    margin-right: 0;
  }
  .review-link {
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .review-link:hover {
    text-decoration: underline;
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
  @media (max-width: 960px) {
    .review-overview-body {
      grid-template-columns: 1fr;
    }
    .review-conversation {
      position: static;
    }
  }
</style>
