<script lang="ts">
  import { isResolved, threadGist } from './page';
  import type { Chain } from './types';

  let {
    chain,
    you = '',
    selected = false,
    onopen,
    onselect,
  }: {
    chain: Chain;
    you?: string;
    selected?: boolean;
    onopen: () => void;
    onselect?: (selected: boolean) => void;
  } = $props();

  const gist = $derived(threadGist(chain, you));
  const resolved = $derived(isResolved(chain));
  const count = $derived(gist ? gist.replies + 1 : 0);
</script>

<!-- A thread's mark beside its lines (ATM-1375): small, as the diff's width is the reader's; its thread is in the
     threads panel, which a click scrolls to -->
{#if gist}
  <button
    class="thread-mark"
    class:resolved
    class:waits={gist.waitsOnYou}
    class:selected
    data-chain={chain.id}
    data-resolved={resolved ? '' : undefined}
    aria-label="{resolved ? 'Resolved thread' : 'Thread'} by {gist.author}, {count} {count === 1
      ? 'comment'
      : 'comments'}{gist.waitsOnYou ? ', waits on you' : ''}: show it in the threads"
    title="{gist.author}: {gist.firstLine}"
    onclick={onopen}
    onmouseenter={() => onselect?.(true)}
    onmouseleave={() => onselect?.(false)}
    onfocus={() => onselect?.(true)}
    onblur={() => onselect?.(false)}
  >
    <span class="thread-mark-count">{count}</span>
  </button>
{/if}

<style>
  .thread-mark {
    pointer-events: auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: var(--space-7);
    height: var(--space-7);
    padding: 0 var(--space-1);
    border: none;
    border-radius: var(--radius-pill);
    border-bottom-left-radius: 0;
    background: var(--accent);
    color: var(--on-accent);
    font-family: var(--font-sans);
    font-size: var(--text-2xs);
    font-weight: 700;
    line-height: 1;
    cursor: pointer;
    box-shadow: 0 0 0 1px var(--bg);
  }
  .thread-mark.waits {
    background: var(--purple);
  }
  .thread-mark.resolved {
    background: color-mix(in srgb, var(--green) 70%, var(--surface));
  }
  .thread-mark:hover,
  .thread-mark:focus-visible,
  .thread-mark.selected {
    outline: 2px solid var(--yellow);
    outline-offset: 1px;
  }
</style>
