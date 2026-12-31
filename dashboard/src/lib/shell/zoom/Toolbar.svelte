<script lang="ts">
  import type { Snippet } from 'svelte';
  import HistoryArrows from '../HistoryArrows.svelte';
  import CrumbBar from './CrumbBar.svelte';
  import ProjectSwitcher from './ProjectSwitcher.svelte';
  import QueueBar from './QueueBar.svelte';
  import QueueStart from './QueueStart.svelte';

  interface Props {
    end?: Snippet;
  }
  let { end }: Props = $props();
</script>

<!-- Row 2 under the zoom shell, the window's for the tab shown, as a browser's address row (docs/zoom-shell-tabs-design.md
     §3, ATM-1449): Back and Forward, the crumbs, then what is the window's across screens -->
<div class="toolbar" id="toolbar">
  <HistoryArrows />
  <CrumbBar />
  <div class="toolbar-end" id="toolbar-end">
    <QueueStart /><QueueBar /><ProjectSwitcher docked />{@render end?.()}
  </div>
</div>

<style>
  /* The title bar's width, pinned right under it */
  .toolbar {
    align-items: center;
    background: var(--surface2);
    border-bottom: 1px solid var(--border);
    box-sizing: border-box;
    display: flex;
    gap: var(--space-3);
    height: var(--crumb-bar-height);
    margin: 0 calc(-1 * var(--space-9)) 0 calc(-1 * (var(--space-9) + var(--sidebar-rail, 0px)));
    padding: 0 var(--space-3);
    position: sticky;
    top: var(--titlebar-height);
    z-index: 49;
  }
  .toolbar-end {
    align-items: center;
    display: flex;
    flex: none;
    gap: var(--space-3);
    margin-left: auto;
    min-width: 0;
  }
  /* ⋯ as a quiet icon button of the row's height, as the arrows are */
  .toolbar-end :global(.settings-btn) {
    background: none;
    border-color: transparent;
    height: 24px;
    width: 24px;
  }
  .toolbar-end :global(.settings-btn:hover) {
    background: var(--surface);
  }
</style>
