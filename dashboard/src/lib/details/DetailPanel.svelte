<script lang="ts">
  import { untrack } from 'svelte';
  import { dashboard } from '../state.svelte';
  import { taskPageAddress } from '../address';
  import { taskLabel } from '../keys';
  import { currentAddress, navigate } from '../navigation';
  import { inApp } from '../api/http';
  import { tabActions, wantsNewTab } from '../tab-actions';
  import Icon from '../ui/Icon.svelte';
  import TaskDetails from './TaskDetails.svelte';
  import { DetailSource } from '../detail-source.svelte';

  // The task's details over the page (`?task=`): its content is `TaskDetails`, which the task's own page shows too
  // (ATM-805). An archived task opens too (listed with "Include archived"). Read from atm by its key (ATM-1222), again
  // with each change atm tells of (each load of the page's data)
  const shown = new DetailSource();
  $effect(() => {
    void dashboard.loadedAt;
    void shown.show(dashboard.projectId, dashboard.detailOpen ? dashboard.detailId : null, dashboard.collection);
  });
  const task = $derived(shown.current?.task);
  // Once atm answers, the address names the task by its key (it was opened by any reference); a task opened on the
  // Omniboard that atm says isn't there opens its project instead
  $effect(() => {
    // Only atm's answer moves it: what the state reads to decide isn't followed
    const answered = task;
    const missing = shown.missing;
    untrack(() => {
      if (answered) dashboard.nameShownTask(answered);
      else if (missing) dashboard.shownTaskMissing();
    });
  });
  const archived = $derived(task?.derived?.archived === true);
  // The task's own page (/projects/<id>/tasks/<key>, docs/tab-focused-layout-design.md §5.3), for a project's task
  const pageHref = $derived.by(() => {
    void dashboard.address; // follows the address, as the dashboard's own links do
    return task && !archived && dashboard.projectId
      ? taskPageAddress(currentAddress(), dashboard.projectId, taskLabel(task))
      : null;
  });
  // As any link: in place, or a new tab with ⌘-click, Ctrl-click or a middle click (in the app, the app's tab)
  const tabs = tabActions();
  function openPage(e: MouseEvent, href: string) {
    if (wantsNewTab(e)) {
      if (!inApp) return;
      e.preventDefault();
      tabs.open(href);
      return;
    }
    e.preventDefault();
    navigate(href);
  }

  function onOverlayClick(e: MouseEvent) {
    if (e.target === e.currentTarget) dashboard.closeDetail();
  }

  // Escape closes the panel when it is open and nothing else took the key (ATM-680, audit D11): a composer, a menu or
  // a dialog that handles its own Escape keeps the panel open
  function onKeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || !dashboard.detailOpen) return;
    dashboard.closeDetail();
  }
</script>

<svelte:document onkeydown={onKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Escape closes, see above) -->
<div class="detail-overlay" class:open={dashboard.detailOpen} id="detail-overlay" onclick={onOverlayClick}>
  <div class="detail-panel" id="detail-panel">
    {#if task}
      <TaskDetails {task} {archived} linked={shown.current?.linked} onclose={() => dashboard.closeDetail()}>
        {#snippet actions()}
          {#if pageHref}
            <a
              class="detail-open-page"
              id="detail-open-page"
              href={pageHref}
              title="Open as a page"
              aria-label="Open as a page"
              onclick={(e) => openPage(e, pageHref)}><Icon name="maximize-2" size={14} /></a
            >
          {/if}
        {/snippet}
      </TaskDetails>
    {:else if shown.missing}
      <!-- A reference that names no task: atm says so (the page holds no list of the tasks to check it against) -->
      <p class="detail-missing" id="detail-missing">No task {dashboard.detailId} in this project.</p>
    {/if}
  </div>
</div>

<style>
  /* Over the page, dimmed, the details in its middle; shown while a task is open (ATM-745: from app.css, where the
     dialogs shared it) */
  .detail-overlay {
    display: none;
    position: fixed;
    inset: 0;
    background: var(--overlay);
    z-index: 100;
    justify-content: center;
    align-items: center;
  }
  .detail-overlay.open {
    display: flex;
  }
  /* T-280: the title and badges stay; below, the section rail and the sections (TaskDetails.svelte) */
  .detail-panel {
    display: flex;
    flex-direction: column;
    position: relative;
    width: 90%;
    max-width: 680px;
    max-height: 80vh;
    overflow: hidden;
    padding: var(--space-7) var(--space-8);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-xl);
  }
  /* A heading in the details, as before the move (the title's own size is TaskDetails') */
  .detail-panel :global(h3) {
    font-size: var(--text-2xl);
    margin-bottom: var(--space-7);
    padding-right: var(--space-10);
  }
  .detail-missing {
    color: var(--text-muted);
  }
  .detail-open-page {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: var(--radius-md);
    color: var(--text-muted);
  }
  .detail-open-page:hover {
    color: var(--text);
    background: var(--surface2);
  }
</style>
