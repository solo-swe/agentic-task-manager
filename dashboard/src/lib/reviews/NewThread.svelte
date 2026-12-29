<script lang="ts">
  import { keymap } from '../keymap.svelte';
  import { keyLabel } from '../shortcuts';
  import ComposerActions from './ComposerActions.svelte';
  import { draftActions } from './drafts';
  import { focusOnShow } from './focus';
  import { postsComment } from './keys';
  import { forgetUnsent, keepsUnsent, NEW_THREAD, unsent } from './unsent';
  import type { LineSelection } from './types';

  let {
    path,
    at,
    busy = false,
    oncomment,
    onwhere,
    ondone,
  }: {
    path: string;
    at: LineSelection | null;
    busy?: boolean;
    oncomment: (body: string) => Promise<string | null> | void;
    onwhere?: () => void;
    ondone: () => void;
  } = $props();

  const drafts = draftActions();
  const drafting = $derived(!!drafts && drafts.pending > 0);
  let body = $state(unsent(NEW_THREAD)?.text ?? '');
  let saving = $state(false);
  let refused = $state<string | null>(null);
  const postKey = $derived(keyLabel(keymap.value, 'review_post_comment'));

  const where = $derived(
    at === null
      ? path
      : `${path} · ${at.lines[0] === at.lines[1] ? `Line ${at.lines[0]}` : `Lines ${at.lines[0]}–${at.lines[1]}`}` +
          (at.side === 'old' ? ' (before)' : ''),
  );

  async function save(asDraft: boolean) {
    const text = body.trim();
    if (!text || saving) return;
    saving = true;
    refused = null;
    const problem = asDraft && drafts ? await drafts.comment(path, at, text) : await oncomment(text);
    saving = false;
    if (typeof problem === 'string') refused = problem;
    else finish();
  }
  function finish() {
    forgetUnsent(NEW_THREAD);
    body = '';
    ondone();
  }
</script>

<!-- A thread being started (ATM-1375): written here, in the threads, at its place among them; its lines stay picked
     in the diff until it is sent or canceled -->
<form
  class="diff-composer new-thread"
  aria-label="New thread on {where}"
  onsubmit={(e) => {
    e.preventDefault();
    void save(drafting);
  }}
>
  <div class="diff-composer-where">
    <span class="diff-composer-plus" aria-hidden="true">+</span>
    {#if onwhere}<button type="button" class="new-thread-where" onclick={onwhere}>{where}</button>{:else}{where}{/if}
  </div>
  <textarea
    class="diff-composer-body"
    aria-label="Comment on {where}"
    rows="3"
    placeholder="Leave a comment…"
    bind:value={body}
    {@attach keepsUnsent(NEW_THREAD, focusOnShow)}
    onkeydown={(e) => {
      if (e.key === 'Escape') finish();
      if (postsComment(e, keymap.value)) void save(drafting);
    }}></textarea>
  {#if refused}<p class="diff-composer-problem" role="alert">Not saved: {refused}</p>{/if}
  <div class="diff-composer-actions">
    {#if postKey}<span class="diff-composer-hint">{postKey} to {drafting ? 'add to your review' : 'comment'}</span>{/if}
    <ComposerActions
      ready={!!body.trim() && !busy && !saving}
      {drafting}
      now={() => void save(false)}
      oncancel={finish}
      ondraft={drafts ? () => void save(true) : undefined}
    />
  </div>
</form>

<style>
  .diff-composer {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin: 0 0 var(--space-5);
    padding: var(--space-5) var(--space-6);
    border: 1px solid var(--accent);
    border-left-width: 3px;
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: 0 4px 14px color-mix(in srgb, var(--overlay) 18%, transparent);
    font-family: var(--font-sans);
    font-size: var(--text-md);
  }
  .diff-composer-where {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .new-thread-where {
    overflow: hidden;
    padding: 0;
    border: none;
    background: none;
    color: var(--accent);
    font: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .new-thread-where:hover {
    text-decoration: underline;
  }
  .diff-composer-plus {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: var(--space-7);
    height: var(--space-7);
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 700;
  }
  .diff-composer-body {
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
  .diff-composer-body:focus {
    outline: none;
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 20%, transparent);
  }
  .diff-composer-problem {
    margin: 0;
    color: var(--red);
    font-size: var(--text-sm);
  }
  .diff-composer-hint {
    flex-basis: 100%;
    color: var(--text-muted);
    font-size: var(--text-xs);
  }
  .diff-composer-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-3);
  }
  .diff-composer-actions :global(button) {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-6);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    white-space: nowrap;
    cursor: pointer;
  }
  .diff-composer-actions :global(button.primary) {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .diff-composer-actions :global(button:disabled) {
    opacity: 0.5;
    cursor: default;
  }
</style>
