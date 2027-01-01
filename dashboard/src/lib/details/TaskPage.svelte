<script lang="ts">
  import { untrack, type Snippet } from 'svelte';
  import InTitleBar from '../shell/InTitleBar.svelte';
  import { dashboard } from '../state.svelte';
  import TaskDetails from './TaskDetails.svelte';
  import DetailFailed from './DetailFailed.svelte';
  import { DetailSource } from '../detail-source.svelte';
  import { clashSource } from '../clash-source.svelte';
  import { shownTab } from '../shown-tab';

  let { reference }: { reference: string } = $props();

  const shown = new DetailSource();
  const ask = () => shown.show(dashboard.loaded ? dashboard.projectId : null, reference, dashboard.collection);
  $effect(() => {
    void dashboard.loadedAt;
    void ask();
    if (dashboard.loaded) void clashSource.show(dashboard.projectId);
  });
  const answered = $derived(shown.current?.task);
  $effect(() => {
    if (answered) untrack(() => dashboard.forgetCard());
  });
  const task = $derived(answered ?? (shown.missing ? undefined : (dashboard.cardOf(reference) ?? undefined)));
  const archived = $derived(task?.derived?.archived === true);
</script>

{#snippet inTitleBar(head: Snippet)}<InTitleBar replacesTitle>{@render head()}</InTitleBar>{/snippet}

<div class="task-page" id="task-page" data-task={task?.id ?? ''}>
  {#if task}
    <div class="detail-panel task-page-panel">
      {#key `${shownTab()}:${task.id}`}
        <TaskDetails
          {task}
          {archived}
          linked={shown.current?.linked}
          partial={!answered}
          onretry={shown.failed ? ask : undefined}
          titleHost={dashboard.zoomShell ? undefined : inTitleBar}
        />
      {/key}
    </div>
  {:else if shown.failed}
    <DetailFailed onretry={ask} />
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
