<script lang="ts">
  import Icon from '../ui/Icon.svelte';
  import type { OfferedSearch } from './search.svelte';

  let { offered }: { offered: OfferedSearch } = $props();

  const SEARCH_PAUSE_MS = 250;

  let text = $derived(offered.q);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let input = $state<HTMLInputElement>();

  function typed(next: string) {
    text = next;
    clearTimeout(timer);
    timer = setTimeout(() => offered.search(next.trim()), SEARCH_PAUSE_MS);
  }

  function clear() {
    clearTimeout(timer);
    text = '';
    offered.search('');
    input?.focus();
  }

  function onKeydown(e: KeyboardEvent) {
    const typing = e.target instanceof Element && e.target.closest('input, textarea, select, [contenteditable]');
    if (e.key === '/' && !e.metaKey && !e.ctrlKey && !typing) {
      e.preventDefault();
      input?.focus();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<label class="task-search review-search-box">
  <Icon name="search" size={14} />
  <input
    class="review-search"
    type="search"
    placeholder={offered.placeholder ?? 'Search reviews'}
    aria-label={offered.placeholder ?? 'Search reviews'}
    title={offered.title ?? 'Search the reviews’ titles, summaries and comments (/)'}
    bind:this={input}
    value={text}
    oninput={(e) => typed(e.currentTarget.value)}
  />
  {#if text}
    <button class="search-clear" aria-label="Clear search" onclick={clear}><Icon name="x" size={12} /></button>
  {:else}
    <kbd class="search-key" aria-hidden="true">/</kbd>
  {/if}
</label>
<!-- What the list puts beside its search: All reviews' project filter (ATM-757) -->
{@render offered.aside?.()}
