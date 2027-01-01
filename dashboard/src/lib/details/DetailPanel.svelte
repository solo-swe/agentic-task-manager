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
  import DetailFailed from './DetailFailed.svelte';
  import { DetailSource } from '../detail-source.svelte';
  import { shownTab } from '../shown-tab';

  const shown = new DetailSource();
  const ask = () =>
    shown.show(dashboard.projectId, dashboard.detailOpen ? dashboard.detailId : null, dashboard.collection);
  $effect(() => {
    void dashboard.loadedAt;
    void ask();
  });
  const answered = $derived(shown.current?.task);
  const card = $derived(
    answered || shown.missing || !dashboard.detailOpen ? null : dashboard.cardOf(dashboard.detailId),
  );
  const task = $derived(answered ?? card ?? undefined);
  $effect(() => {
    const named = answered;
    const missing = shown.missing;
    untrack(() => {
      if (named) {
        dashboard.forgetCard();
        dashboard.nameShownTask(named);
      } else if (missing) dashboard.shownTaskMissing();
    });
  });
  const archived = $derived(task?.derived?.archived === true);
  const pageHref = $derived.by(() => {
    void dashboard.address;
    return task && !archived && dashboard.projectId && dashboard.collection !== 'inbox'
      ? taskPageAddress(currentAddress(), dashboard.projectId, taskLabel(task))
      : null;
  });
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

  function onKeydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || !dashboard.detailOpen) return;
    dashboard.closeDetail();
  }

  let panel: HTMLElement;
  let opener: HTMLElement | null = null;
  $effect(() => {
    if (dashboard.detailOpen) {
      untrack(() => {
        const active = document.activeElement;
        if (!(active instanceof HTMLElement) || active === document.body || panel.contains(active)) return;
        opener = active;
        active.blur();
      });
    } else if (opener) {
      const back = opener;
      opener = null;
      const active = document.activeElement;
      if (back.isConnected && (active === document.body || panel.contains(active))) back.focus({ preventScroll: true });
    }
  });
</script>

<svelte:document onkeydown={onKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (Escape closes, see above) -->
<div class="detail-overlay" class:open={dashboard.detailOpen} id="detail-overlay" onclick={onOverlayClick}>
  <div class="detail-panel" id="detail-panel" bind:this={panel}>
    {#if task}
      {#key `${shownTab()}:${task.id}`}
        <TaskDetails
          {task}
          {archived}
          linked={shown.current?.linked}
          partial={!answered}
          onretry={shown.failed ? ask : undefined}
          onclose={() => dashboard.closeDetail()}
        >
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
      {/key}
    {:else if shown.failed && dashboard.detailOpen}
      <DetailFailed onretry={ask} />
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
