<script lang="ts">
  // A task's own page (ATM-805, docs/tab-focused-layout-design.md §5.3): /projects/<id>/tasks/<key>, the details
  // panel's content at the page's width, in either layout and on the web. Back returns to where it was opened from.
  // Tab-focused (ATM-830), its header is up in the app's title bar, in the tab title's place, and the details fill the
  // tab's content (app.css)
  import type { Snippet } from 'svelte';
  import InTitleBar from '../shell/InTitleBar.svelte';
  import { dashboard } from '../state.svelte';
  import TaskDetails from './TaskDetails.svelte';
  import { DetailSource } from '../detail-source.svelte';
  import { clashSource } from '../clash-source.svelte';

  let { reference }: { reference: string } = $props();

  // By its key, an earlier key, an alias or its ID, an archived task too: atm finds it (ATM-1222), again with each
  // change atm tells of (each load of the page's data)
  const shown = new DetailSource();
  $effect(() => {
    void dashboard.loadedAt;
    void shown.show(dashboard.loaded ? dashboard.projectId : null, reference, dashboard.collection);
    // Its clashes too (ATM-1233)
    if (dashboard.loaded) void clashSource.show(dashboard.projectId);
  });
  const task = $derived(shown.current?.task);
  const archived = $derived(task?.derived?.archived === true);
</script>

{#snippet inTitleBar(head: Snippet)}<InTitleBar replacesTitle>{@render head()}</InTitleBar>{/snippet}

<div class="task-page" id="task-page" data-task={task?.id ?? ''}>
  {#if task}
    <div class="detail-panel task-page-panel">
      <TaskDetails {task} {archived} linked={shown.current?.linked} titleHost={inTitleBar} />
    </div>
  {:else if shown.missing}
    <p class="task-page-missing" id="task-page-missing">
      No task <strong>{reference}</strong> in {dashboard.projectName}.
    </p>
  {/if}
</div>

<style>
  /* The details at the page's width, up to a reading width, scrolling inside as the panel does; down to the status
     bar (basis 0, as the boards, T-265). ATM-745: from app.css */
  .task-page {
    flex: 1 1 0;
    display: flex;
    justify-content: center;
    min-height: 320px;
  }
  .task-page-panel {
    display: flex;
    flex-direction: column;
    position: relative;
    width: 100%;
    max-width: 960px;
    overflow: hidden;
    padding: var(--space-7) var(--space-8);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-xl);
  }
  /* A heading in the details, as before the move (the title's own size is TaskDetails') */
  .task-page-panel :global(h3) {
    font-size: var(--text-2xl);
    margin-bottom: var(--space-7);
    padding-right: var(--space-10);
  }
  /* Tab-focused (ATM-830, Hakan in CR-228): a task's page is the tab's content, not a panel: the whole width, no
     frame; its header is up in the app's title bar. The webapp's and the project-focused layout's are as above */
  :global(html[data-layout='tab']) .task-page-panel {
    max-width: none;
    padding: 0;
    border: none;
    border-radius: 0;
    background: transparent;
  }
  .task-page-missing {
    color: var(--text-muted);
  }
</style>
