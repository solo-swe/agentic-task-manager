<script lang="ts">
  import CompMd from '../documents/CompMd.svelte';
  import { formatWhen } from '../format';
  import Icon from '../ui/Icon.svelte';
  import ComposerActions from './ComposerActions.svelte';
  import { draftActions } from './drafts';
  import { untrack } from 'svelte';
  import { focusOnShow } from './focus';
  import { commentEdits, documentLinks, fileTexts, taskLinks } from './links';
  import { threadGist } from './page';
  import type { ThreadFolds } from './thread-folds.svelte';
  import type { Chain, ReviewComment } from './types';
  import { forgetUnsent, keepsUnsent, unsent } from './unsent';
  import { seenInView, unseenMarks } from './unseen';

  // A chain of comments (docs/code-review-design.md §3.4, §3.7, ATM-573, ATM-574), in place under its lines in the diff
  // viewer: its lines (the diff shows the file and the text, so the chain doesn't repeat them), each comment with its
  // author and time, its replies, Resolve while open and a resolved check (and Reopen) once resolved; a resolved
  // chain folds to one line until shown, Reopen still at hand. Hovering or focusing it, or clicking it, selects it
  // (`onselect`): the diff marks its lines. `detailed` (the Comments tab, away from the diff), it names its file,
  // as a link (`onwhere`), and shows the text it was made on. Comments are task text (I1): rendered by CompMD, never
  // run. What a reply or a resolve does is the page's (`onreply`, `onresolve`); without them the chain is only read.
  let {
    chain,
    detailed = false,
    selected = false,
    onreply,
    onresolve,
    onwhere,
    onselect,
    folds,
    you = '',
  }: {
    chain: Chain;
    detailed?: boolean;
    selected?: boolean;
    /** In the threads sidebar (ATM-1137): which threads are collapsed, the review's; its header opens or collapses it */
    folds?: ThreadFolds;
    /** The reader, for whether the thread waits on them */
    you?: string;
    onreply?: (to: string, body: string) => void;
    onresolve?: (comment: string, resolved: boolean) => void;
    onwhere?: () => void;
    /** Selected (true) while hovered or focused, or clicked to keep it so; let go (false) */
    onselect?: (selected: boolean, keep: boolean) => void;
  } = $props();

  /** A link in a comment to a document of the project: what the review's page does with it (ATM-586) */
  const openLink = documentLinks();
  /** A task's key in a comment: a link to it, for a task the page knows (ATM-593) */
  const tasks = taskLinks();
  /** The project's files a comment names in its own frontmatter (ATM-1102) */
  const readText = fileTexts();

  /** What drafting does on this page (ATM-612); none where drafts can't be kept */
  const drafts = draftActions();
  /** Which comments came since the page opened (ATM-733): marked New until they have been in view */
  const marks = unseenMarks();

  // A reply or an edit being written here comes back when this chain's box is made again (ATM-732: an update of the
  // review that cuts the diff's rows again above it, a comment from an agent arriving): kept in `unsent`, by comment
  const everyComment = (list: ReviewComment[]): ReviewComment[] => list.flatMap((c) => [c, ...everyComment(c.replies)]);
  const keptFor = (prefix: string) =>
    untrack(() =>
      everyComment(chain.comments)
        .map((c) => ({ c, kept: unsent(`${prefix}:${c.id}`) }))
        .find((k) => k.kept),
    );
  const keptReply = keptFor('reply');
  const keptEdit = keptFor('edit');

  let replyingTo = $state<string | null>(keptReply?.c.id ?? null);
  let draft = $state(keptReply?.kept?.text ?? '');
  let refused = $state<string | null>(null);

  function closeReply() {
    if (replyingTo) forgetUnsent(`reply:${replyingTo}`);
    replyingTo = null;
    draft = '';
    refused = null;
  }

  /** The reply sent at once, or kept as a draft (`asDraft`); a draft refused keeps the box with why */
  async function send(asDraft = false) {
    const body = draft.trim();
    const to = replyingTo;
    if (!body || !to) return;
    if (asDraft && drafts) {
      refused = await drafts.reply(to, body);
      if (refused === null) closeReply();
      return;
    }
    onreply?.(to, body);
    closeReply();
  }
  /** The form's submit, and ⌘ Enter: the main action, adding a draft while the user has some */
  const submitReply = () => void send(!!drafts && drafts.pending > 0);

  /** Editing one's own comment (ATM-638); none on an ended review or a page that can't */
  const edits = commentEdits();
  /** A comment whose text you may change here: a draft of yours, or one you wrote */
  const editable = (c: ReviewComment) => (c.draft ? !!drafts : !!edits && !!c.editable);

  // A draft's text, or one's own comment's, changed in place (ATM-612, ATM-638)
  let editing = $state<string | null>(keptEdit?.c.id ?? null);
  let editingDraft = !!keptEdit?.c.draft;
  let editText = $state(keptEdit?.kept?.text ?? '');
  let editRefused = $state<string | null>(null);
  function startEdit(c: ReviewComment) {
    editing = c.id;
    editingDraft = !!c.draft;
    editText = c.body;
    editRefused = null;
  }
  function stopEdit() {
    if (editing) forgetUnsent(`edit:${editing}`);
    editing = null;
  }
  async function saveEdit() {
    const body = editText.trim();
    if (!body || !editing) return;
    const by = editingDraft ? drafts?.edit : edits?.edit;
    if (!by) return;
    editRefused = await by(editing, body);
    if (editRefused === null) stopEdit();
  }

  const a = $derived(chain.anchor);
  const lines = $derived(
    a.lines ? (a.lines[0] === a.lines[1] ? `Line ${a.lines[0]}` : `Lines ${a.lines[0]}–${a.lines[1]}`) : null,
  );
  /** Where it is: its lines (and side); `detailed`, its file too; the review's own, the review */
  const where = $derived(
    !a.path
      ? 'The review'
      : [detailed ? a.path : null, lines ?? (detailed ? null : 'The file'), a.side === 'old' ? 'before' : null]
          .filter(Boolean)
          .join(' · '),
  );

  const resolved = $derived(chain.comments.length > 0 && chain.comments.every((c) => c.resolved === true));
  /** A resolved chain opened to read it */
  let opened = $state(false);
  /** In the sidebar, as its folds say; under its lines, a resolved one until opened */
  const folded = $derived(folds ? folds.collapsed(chain) : resolved && !opened);
  /** Who began it, when, its first line, its replies and whether it waits on you: its header in the sidebar */
  const gist = $derived(folds ? threadGist(chain, you) : null);
  const first = $derived(chain.comments[0]);

  const when = (at: string) => {
    const ts = Date.parse(at);
    return Number.isNaN(ts) ? at : formatWhen(ts, Date.now());
  };
  const initials = (name: string) =>
    name
      .split(/[\s:._-]+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]!.toUpperCase())
      .join('');
</script>

{#snippet comment(c: ReviewComment, depth: number)}
  <li
    class="chain-comment"
    class:unseen={marks?.isNew(c.id)}
    data-comment={c.id}
    data-depth={depth}
    {@attach seenInView(c.id, marks)}
  >
    {#if c.resolved !== null && onresolve && !c.resolved}
      <div class="chain-state">
        <button class="chain-button chain-resolve" onclick={() => onresolve?.(c.id, true)}
          ><Icon name="circle-check" size={14} /> Resolve</button
        >
      </div>
    {:else if c.resolved}
      <div class="chain-state resolved">
        <Icon name="circle-check" size={14} />
        <span class="chain-state-label">Resolved</span>
        {#if onresolve}
          <button class="chain-button" onclick={() => onresolve?.(c.id, false)}
            ><Icon name="rotate-ccw" size={13} /> Reopen</button
          >
        {/if}
      </div>
    {/if}
    <div class="chain-meta">
      <span class="chain-avatar" aria-hidden="true">{initials(c.author)}</span>
      <strong class="chain-author">{c.author}</strong>
      {#if c.poke}<span class="chain-poke" title="A nudge its agent answers, saying where the review stands"
          ><Icon name="bell" size={12} /> Poke</span
        >{/if}
      {#if c.draft}<span class="chain-draft" title="Only you see it: sent with your review"
          ><Icon name="pencil" size={12} /> Draft</span
        >{/if}
      {#if marks?.isNew(c.id)}<span class="chain-new" title="Came while you had the review open">New</span>{/if}
      <time class="chain-time" datetime={c.at}>{when(c.at)}</time>
      {#if editable(c) && editing !== c.id}
        <span class="chain-draft-actions">
          <button
            class="chain-button chain-draft-edit"
            aria-label={c.draft ? 'Edit draft' : 'Edit comment'}
            onclick={() => startEdit(c)}><Icon name="pencil" size={13} /> Edit</button
          >
          {#if c.draft && drafts}
            <button
              class="chain-button chain-draft-remove"
              aria-label="Remove draft"
              onclick={() => void drafts.remove(c.id)}><Icon name="trash-2" size={13} /> Remove</button
            >
          {/if}
        </span>
      {/if}
    </div>
    {#if editing === c.id}
      <form
        class="chain-reply chain-draft-editor"
        onsubmit={(e) => {
          e.preventDefault();
          void saveEdit();
        }}
      >
        <textarea
          aria-label={c.draft ? 'Edit your draft' : 'Edit your comment'}
          bind:value={editText}
          rows="3"
          {@attach keepsUnsent(`edit:${c.id}`, focusOnShow)}
          onkeydown={(e) => {
            if (e.key === 'Escape') stopEdit();
            if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) void saveEdit();
          }}></textarea>
        {#if editRefused}<p class="chain-problem" role="alert">Not saved: {editRefused}</p>{/if}
        <div class="chain-actions">
          <button type="button" class="chain-button" onclick={stopEdit}>Cancel</button>
          <button type="submit" class="chain-button primary" disabled={!editText.trim()}>Save</button>
        </div>
      </form>
    {:else if c.body.trim()}
      <!-- Drawn in its turn, nearest the view first, its text as written until then (ATM-789): a review of many comments
           opened at once froze the page for each, and left the page busy after it was gone -->
      <div class="chain-body"><CompMd text={c.body} plain={c.body} onopen={openLink} {tasks} {readText} /></div>
    {:else if c.poke}
      <div class="chain-body chain-poke-empty">Poked</div>
    {/if}
    {#if c.draft && c.refusal && editing !== c.id}
      <!-- Refused the last time it was sent (ATM-1127): kept, the others sent; edit or remove it to send the rest -->
      <p class="chain-problem chain-draft-refused" role="status">Not sent: {c.refusal}</p>
    {/if}
    {#if onreply && !c.draft}
      {#if replyingTo === c.id}
        <form
          class="chain-reply"
          onsubmit={(e) => {
            e.preventDefault();
            submitReply();
          }}
        >
          <textarea
            aria-label="Reply to {c.author}"
            bind:value={draft}
            rows="3"
            placeholder="Reply…"
            {@attach keepsUnsent(`reply:${c.id}`, focusOnShow, () => ({ kind: 'reply', to: c.id }))}
            onkeydown={(e) => {
              if (e.key === 'Escape') closeReply();
              if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) submitReply();
            }}></textarea>
          {#if refused}<p class="chain-problem" role="alert">Not saved: {refused}</p>{/if}
          <div class="chain-actions">
            <ComposerActions
              reply
              buttonClass="chain-button"
              ready={!!draft.trim()}
              drafting={!!drafts && drafts.pending > 0}
              now={() => void send(false)}
              oncancel={closeReply}
              ondraft={drafts ? () => void send(true) : undefined}
            />
          </div>
        </form>
      {:else}
        <button class="chain-link chain-reply-button" onclick={() => (replyingTo = c.id)}
          ><Icon name="reply" size={13} /> Reply</button
        >
      {/if}
    {/if}
    {#if c.replies.length}
      <ul class="chain-replies">
        {#each c.replies as reply (reply.id)}{@render comment(reply, depth + 1)}{/each}
      </ul>
    {/if}
  </li>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events (hovering or
     clicking a chain marks its lines; focusing it, with the keyboard, does too) -->
<section
  class="chain"
  class:resolved
  class:selected
  data-chain={chain.id}
  data-resolved={resolved ? '' : undefined}
  aria-label="Comments on {where}"
  onmouseenter={() => onselect?.(true, false)}
  onmouseleave={() => onselect?.(false, false)}
  onfocusin={() => onselect?.(true, false)}
  onclick={(e) => {
    if (!(e.target as Element).closest('button, a, textarea, input')) onselect?.(true, true);
  }}
>
  <header class="chain-where">
    {#if onwhere}<button class="chain-link chain-where-link" onclick={onwhere}>{where}</button>{:else}<span
        >{where}</span
      >{/if}
    {#if folds && resolved}
      <span class="chain-folded-note"><Icon name="circle-check" size={13} /> Resolved</span>
      {#if folded && onresolve && first}
        <button class="chain-button" onclick={() => onresolve?.(first.id, false)}
          ><Icon name="rotate-ccw" size={13} /> Reopen</button
        >
      {/if}
    {:else if resolved}
      <span class="chain-folded-note"
        ><Icon name="circle-check" size={13} /> Resolved{folded && first ? ` · ${first.author}` : ''}</span
      >
      {#if folded && onresolve && first}
        <button class="chain-button" onclick={() => onresolve?.(first.id, false)}
          ><Icon name="rotate-ccw" size={13} /> Reopen</button
        >
      {/if}
      <button class="chain-link chain-toggle" aria-expanded={!folded} onclick={() => (opened = !opened)}
        >{folded ? 'Show' : 'Hide'}</button
      >
    {/if}
  </header>
  {#if folds && gist}
    <!-- Its header in the sidebar (ATM-1137, ATM-984): who, when, the first line; a click or Enter or Space on it opens
         or collapses the thread, and moves nothing else. Links and buttons are outside it, so they never toggle -->
    <div
      class="chain-gist"
      class:folded
      role="button"
      tabindex="0"
      aria-expanded={!folded}
      title={folded ? 'Show the thread' : 'Collapse the thread'}
      onclick={() => folds.toggle(chain)}
      onkeydown={(e) => {
        if (e.key !== 'Enter' && e.key !== ' ') return;
        e.preventDefault();
        folds.toggle(chain);
      }}
    >
      <Icon name={folded ? 'chevron-right' : 'chevron-down'} size={12} />
      <strong class="chain-gist-author">{gist.author}</strong>
      <time class="chain-time" datetime={gist.at}>{when(gist.at)}</time>
      {#if folded}<span class="chain-gist-line">{gist.firstLine}</span>{/if}
      {#if folded && gist.replies}<span class="chain-gist-replies"
          >{gist.replies} {gist.replies === 1 ? 'reply' : 'replies'}</span
        >{/if}
      {#if gist.waitsOnYou}<span class="chain-gist-waits" title="Open, and its latest comment isn’t yours"
          >Waits on you</span
        >{/if}
    </div>
  {/if}
  {#if !folded}
    {#if detailed && a.quote}<blockquote class="chain-quote">{a.quote}</blockquote>{/if}
    <ul class="chain-comments">
      {#each chain.comments as c (c.id)}{@render comment(c, 0)}{/each}
    </ul>
  {/if}
</section>

<style>
  .chain {
    margin: var(--space-4) var(--space-6) var(--space-4) var(--space-10);
    padding: var(--space-5) var(--space-7);
    border: 1px solid var(--border);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius-lg);
    background: var(--surface);
    font-family: var(--font-sans);
    font-size: var(--text-md);
    line-height: 1.5;
    white-space: normal;
    transition:
      border-color 0.12s ease,
      box-shadow 0.12s ease;
  }
  .chain.resolved {
    border-left-color: var(--green);
    padding-top: var(--space-4);
    padding-bottom: var(--space-4);
  }
  .chain.selected {
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .chain ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .chain-comment + .chain-comment {
    margin-top: var(--space-6);
    padding-top: var(--space-6);
    border-top: 1px solid var(--border);
  }
  .chain-replies {
    margin: var(--space-4) 0 0 var(--space-5);
    padding-left: var(--space-6);
    border-left: 2px solid var(--border);
  }
  .chain-replies > .chain-comment + .chain-comment {
    border-top: none;
    padding-top: 0;
  }
  /* Its rows wrap, whole items to the next line, when the chain is narrow (ATM-651: a balloon in a rendered document's
     margin); a button or a label never breaks inside itself */
  .chain-where {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-4);
    min-height: var(--space-9);
    color: var(--text-muted);
    font-size: var(--text-xs);
    font-weight: 600;
    letter-spacing: 0.02em;
  }
  .chain-folded-note {
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--green);
  }
  /* Its header in the sidebar (ATM-1137): one line, the first line cut short, the whole of it a toggle */
  .chain-gist {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    margin: var(--space-2) calc(-1 * var(--space-3)) 0;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .chain-gist:hover,
  .chain-gist:focus-visible {
    background: var(--surface2);
  }
  .chain-gist-author {
    color: var(--text);
    white-space: nowrap;
  }
  /* A row of its own under who and when, so a narrow sidebar still shows what it says */
  .chain-gist-line {
    order: 1;
    flex: 1 0 100%;
    min-width: 0;
    padding-left: var(--space-6);
    overflow: hidden;
    color: var(--text);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chain-gist-replies {
    white-space: nowrap;
  }
  .chain-gist-waits {
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--purple) 12%, transparent);
    color: var(--purple);
    font-size: var(--text-xs);
    font-weight: 600;
    white-space: nowrap;
  }
  .chain-toggle {
    margin-left: auto;
  }
  .chain-quote {
    margin: var(--space-2) 0 var(--space-4);
    padding: var(--space-2) var(--space-5);
    border-left: 3px solid var(--border);
    color: var(--text-muted);
    font-family: 'SF Mono', Menlo, Consolas, monospace;
    font-size: var(--text-sm);
    white-space: pre-wrap;
  }
  /* Where a top-level comment stands, above it */
  .chain-state {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-3);
    margin: var(--space-2) 0 var(--space-4);
    font-size: var(--text-xs);
  }
  .chain-state.resolved {
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--green) 12%, transparent);
    color: var(--green);
  }
  .chain-state-label {
    font-weight: 600;
  }
  .chain-state.resolved .chain-button {
    margin-left: auto;
  }
  .chain-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2) var(--space-4);
  }
  .chain-author,
  .chain-time {
    white-space: nowrap;
  }
  .chain-avatar {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--space-9);
    height: var(--space-9);
    border-radius: var(--radius-round);
    background: color-mix(in srgb, var(--accent) 18%, var(--surface2));
    color: var(--accent);
    font-size: var(--text-2xs);
    font-weight: 700;
  }
  .chain-author {
    font-weight: 600;
  }
  .chain-time {
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  /* A comment that came while the page was open (ATM-733), until it has been in view */
  .chain-new {
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background: var(--accent);
    color: var(--on-accent);
    font-size: var(--text-xs);
    font-weight: 600;
  }
  .chain-comment.unseen {
    box-shadow: inset 2px 0 0 var(--accent);
  }
  /* A poke (ATM-611): marked by its author, never resolved */
  .chain-poke {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--purple) 12%, transparent);
    color: var(--purple);
    font-size: var(--text-xs);
    font-weight: 600;
  }
  /* A draft (ATM-612): only its author sees it, until they send their review */
  .chain-draft {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-3);
    border-radius: var(--radius-pill);
    background: color-mix(in srgb, var(--yellow) 18%, transparent);
    color: var(--yellow);
    font-size: var(--text-xs);
    font-weight: 600;
  }
  .chain-draft-actions {
    display: inline-flex;
    gap: var(--space-2);
    margin-left: auto;
  }
  .chain-problem {
    margin: var(--space-2) 0 0;
    color: var(--red);
    font-size: var(--text-xs);
  }
  .chain-poke-empty {
    color: var(--text-muted);
    font-style: italic;
  }
  .chain-body {
    margin: var(--space-3) 0 var(--space-3) calc(var(--space-9) + var(--space-4));
  }
  /* A comment waiting its turn: its text as written, as prose, not as code */
  .chain-body :global(.compmd-waiting pre),
  .chain-body :global(.compmd-waiting code) {
    margin: 0;
    font: inherit;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .chain-reply-button {
    margin-left: calc(var(--space-9) + var(--space-4));
  }
  .chain-reply {
    margin: var(--space-3) 0 0 calc(var(--space-9) + var(--space-4));
  }
  .chain-reply textarea {
    width: 100%;
    box-sizing: border-box;
    padding: var(--space-4) var(--space-5);
    border-radius: var(--radius-md);
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  .chain-reply textarea:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 20%, transparent);
  }
  .chain-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-3);
    margin-top: var(--space-3);
  }
  /* A reply box's buttons are ComposerActions' (ATM-612): the chain's button style reaches them */
  .chain :global(.chain-button) {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-xs);
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
  }
  .chain :global(.chain-button:hover) {
    color: var(--text);
    border-color: color-mix(in srgb, var(--text-muted) 60%, var(--border));
  }
  .chain :global(.chain-button.primary) {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .chain :global(.chain-button:disabled) {
    opacity: 0.5;
    cursor: default;
  }
  .chain-resolve:hover {
    color: var(--green);
    border-color: var(--green);
  }
  .chain-link {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    font-size: var(--text-xs);
    white-space: nowrap;
    cursor: pointer;
  }
  .chain-link:hover {
    text-decoration: underline;
  }
  .chain-where-link {
    font-weight: 600;
  }
</style>
