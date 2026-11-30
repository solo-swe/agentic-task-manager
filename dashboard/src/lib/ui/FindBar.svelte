<script lang="ts">
  // The find bar (ATM-794): ⌘F (Ctrl+F elsewhere) on a page that draws a document, the document viewer and a review's
  // diffs; the app's webview has no find of its own, and a browser's doesn't reach CompMD's frames. Only the bar: the
  // text typed, how many matches and which one is shown, next and previous (Enter, ⇧Enter, the arrows), Escape or ×
  // closing it. Its page finds (lib/find.ts) and goes to a match: `onquery`, `onstep`.
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props {
    /** How many matches, and which one is shown (from 0; -1 for none) */
    count: number;
    current: number;
    /** More matches outside what is drawn, where the page can't count them (a review's files further down) */
    more?: string | null;
    onquery: (query: string) => void;
    onstep: (step: 1 | -1) => void;
    onclose: () => void;
  }
  let { count, current, more = null, onquery, onstep, onclose }: Props = $props();

  let query = $state('');
  let input = $state<HTMLInputElement>();
  onMount(() => input?.focus());

  function onKeys(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      // The bar's own: never the page's under it (a panel or the viewer that closes on Escape)
      e.preventDefault();
      e.stopPropagation();
      onclose();
    } else if (e.key === 'Enter') {
      e.preventDefault();
      onstep(e.shiftKey ? -1 : 1);
    }
  }

  const said = $derived(
    !query.trim() ? '' : count === 0 ? (more ?? 'No matches') : `${current + 1} of ${count}${more ? ` · ${more}` : ''}`,
  );
</script>

<div class="find-bar" id="find-bar" role="search" aria-label="Find in the page">
  <Icon name="search" size={14} />
  <input
    bind:this={input}
    bind:value={query}
    class="find-input"
    id="find-input"
    type="search"
    placeholder="Find"
    aria-label="Find"
    autocomplete="off"
    spellcheck="false"
    oninput={() => onquery(query)}
    onkeydown={onKeys}
  />
  <span class="find-count" id="find-count" aria-live="polite">{said}</span>
  <button
    class="find-button"
    id="find-previous"
    aria-label="Previous match"
    title="Previous match (⇧Enter)"
    disabled={count === 0}
    onclick={() => onstep(-1)}><Icon name="chevron-up" size={14} /></button
  >
  <button
    class="find-button"
    id="find-next"
    aria-label="Next match"
    title="Next match (Enter)"
    disabled={count === 0}
    onclick={() => onstep(1)}><Icon name="chevron-down" size={14} /></button
  >
  <button class="find-button" id="find-close" aria-label="Close find" title="Close (Escape)" onclick={() => onclose()}
    ><Icon name="x" size={13} /></button
  >
</div>

<style>
  .find-bar {
    align-items: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: 0 4px 16px color-mix(in srgb, black 25%, transparent);
    color: var(--text-muted);
    display: flex;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
  }
  .find-input {
    background: transparent;
    border: none;
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    min-width: 0;
    outline: none;
    width: 14em;
  }
  .find-count {
    font-size: var(--text-xs);
    white-space: nowrap;
  }
  .find-button {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    padding: var(--space-2);
  }
  .find-button:hover:not(:disabled) {
    background: var(--surface2);
    color: var(--text);
  }
  .find-button:disabled {
    cursor: default;
    opacity: 0.4;
  }
</style>
