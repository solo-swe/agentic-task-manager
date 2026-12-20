<script lang="ts">
  import Icon from '../ui/Icon.svelte';
  import { isResolved, threadGist } from './page';
  import type { Chain } from './types';

  // A thread's mark in the document (docs/review-page-design.md §5, ATM-1137): the thread itself is read and answered
  // in the threads sidebar, so the document shows only this, after the thread's last line: how many comments it has,
  // whether it is resolved or waits on you. Clicking it opens the thread in the sidebar (`onopen`); hovering or
  // focusing it marks its lines (`onselect`), as the thread's box did
  let {
    chain,
    you = '',
    selected = false,
    onopen,
    onselect,
  }: {
    chain: Chain;
    /** The reader, for whether the thread waits on them */
    you?: string;
    selected?: boolean;
    onopen: () => void;
    /** Selected (true) while hovered or focused; let go (false) */
    onselect?: (selected: boolean) => void;
  } = $props();

  const gist = $derived(threadGist(chain, you));
  const resolved = $derived(isResolved(chain));
  const count = $derived(gist ? gist.replies + 1 : 0);
</script>

{#if gist}
  <div class="thread-mark-row">
    <button
      class="thread-mark"
      class:resolved
      class:waits={gist.waitsOnYou}
      class:selected
      data-chain={chain.id}
      data-resolved={resolved ? '' : undefined}
      aria-label="{resolved ? 'Resolved thread' : 'Thread'} by {gist.author}, {count} {count === 1
        ? 'comment'
        : 'comments'}{gist.waitsOnYou ? ', waits on you' : ''}: open it in the threads"
      title="{gist.author}: {gist.firstLine}"
      onclick={onopen}
      onmouseenter={() => onselect?.(true)}
      onmouseleave={() => onselect?.(false)}
      onfocus={() => onselect?.(true)}
      onblur={() => onselect?.(false)}
    >
      <Icon name={resolved ? 'circle-check' : 'message-square'} size={12} />
      <span class="thread-mark-count">{count}</span>
      <span class="thread-mark-author">{gist.author}</span>
      {#if gist.waitsOnYou}<span class="thread-mark-waits">Waits on you</span>{/if}
    </button>
  </div>
{/if}

<style>
  .thread-mark-row {
    padding: var(--space-1) var(--space-6) var(--space-1) var(--space-10);
    font-family: var(--font-sans);
    white-space: normal;
  }
  .thread-mark {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    max-width: 100%;
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--border);
    border-left: 3px solid var(--accent);
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--text-muted);
    font: inherit;
    font-size: var(--text-xs);
    cursor: pointer;
  }
  .thread-mark:hover,
  .thread-mark:focus-visible,
  .thread-mark.selected {
    border-color: var(--accent);
    color: var(--text);
  }
  .thread-mark.resolved {
    border-left-color: var(--green);
  }
  .thread-mark.waits {
    border-left-color: var(--purple);
  }
  .thread-mark-count {
    color: var(--text);
    font-weight: 600;
  }
  .thread-mark-author {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .thread-mark-waits {
    color: var(--purple);
    font-weight: 600;
    white-space: nowrap;
  }
</style>
