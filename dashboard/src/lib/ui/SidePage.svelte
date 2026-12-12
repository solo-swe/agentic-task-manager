<script lang="ts" generics="T extends string">
  // A page of its own laid out as Settings and Help are (ATM-964, docs/settings-page-design.md §3, §4), split as a
  // system's settings window is: a sidebar of its parts from the window's left edge down to the status bar, under what
  // comes first there (Settings' search), and the one chosen beside it. A narrow window stacks the list above
  import type { Snippet } from 'svelte';
  import Icon, { type IconName } from './Icon.svelte';

  let {
    id,
    title,
    items,
    selected,
    onselect,
    top,
    children,
  }: {
    /** Prefix of its elements' ids: `<id>-page`, `<id>-list`, `<id>-item-<item>` */
    id: string;
    title: string;
    items: readonly { id: T; label: string; icon?: IconName }[];
    selected: T;
    onselect: (item: T) => void;
    /** What comes first in the list's column */
    top?: Snippet;
    children: Snippet;
  } = $props();
</script>

<!-- Titled by the title bar above it (App.svelte): the sidebar has no heading of its own -->
<div class="side-page" id="{id}-page">
  <nav class="side-page-side" aria-label={title}>
    {@render top?.()}
    <ul class="side-page-list" id="{id}-list">
      {#each items as item (item.id)}
        <li>
          <button
            class="side-page-item"
            class:selected={item.id === selected}
            id="{id}-item-{item.id}"
            aria-current={item.id === selected ? 'page' : undefined}
            onclick={() => onselect(item.id)}
            >{#if item.icon}<span class="side-page-icon"><Icon name={item.icon} size={14} /></span
              >{/if}{item.label}</button
          >
        </li>
      {/each}
    </ul>
  </nav>
  <div class="side-page-main" id="{id}-main">
    {@render children()}
  </div>
</div>

<style>
  /* The page's whole height under the title bar: the sidebar runs from the window's left edge (past the body's room)
     down to the status bar, one line between it and the part chosen. Its top line is the title bar's bottom edge
     (TitleBar's flush), and it reaches the status bar over that bar's own room above it */
  .side-page {
    display: grid;
    flex: 1;
    font-size: var(--text-md);
    grid-template-columns: 232px minmax(0, 1fr);
    margin: 0 0 calc(-1 * var(--space-7)) calc(-1 * var(--space-9));
    min-height: 0;
  }
  @media (max-width: 720px) {
    .side-page {
      grid-template-columns: 1fr;
      margin-left: 0;
    }
  }
  .side-page-side {
    background: var(--surface);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    padding: var(--space-7) var(--space-5) var(--space-7) var(--space-9);
  }
  .side-page-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .side-page-item {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-md);
    color: var(--text);
    cursor: pointer;
    display: flex;
    font: inherit;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    text-align: left;
    width: 100%;
  }
  .side-page-icon {
    align-items: center;
    background: var(--surface2);
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    display: inline-flex;
    flex: none;
    height: 22px;
    justify-content: center;
    width: 22px;
  }
  .side-page-item:hover {
    background: var(--surface2);
  }
  .side-page-item.selected {
    background: var(--accent);
    color: var(--bg);
    font-weight: 600;
  }
  .side-page-item.selected .side-page-icon {
    background: color-mix(in srgb, var(--bg) 22%, transparent);
    color: inherit;
  }
  .side-page-main {
    min-width: 0;
    padding: var(--space-8) var(--space-10) var(--space-10);
  }
</style>
