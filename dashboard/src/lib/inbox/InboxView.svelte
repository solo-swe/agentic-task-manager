<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { inApp } from '../api/http';
  import { addInboxItem } from '../api/task-edits';
  import { appTabs } from '../app-tabs.svelte';
  import KanbanBoard from '../kanban/KanbanBoard.svelte';
  import { getPref, setPref } from '../prefs';
  import { dashboard } from '../state.svelte';
  import { park, unpark } from '../tab-parked';
  import TaskCard from '../tasks/TaskCard.svelte';
  import TaskGrid from '../tasks/TaskGrid.svelte';
  import { questionQuery } from '../tasks/list-query';
  import { listSource } from '../tasks/list-source.svelte';
  import { loadMore } from '../tasks/load-more';
  import AskedOfYou from './AskedOfYou.svelte';

  type InboxLayout = 'board' | 'list';
  const project = $derived(dashboard.projectId);

  let layout = $state<InboxLayout>(getPref('inboxLayout', 'board') === 'list' ? 'list' : 'board');
  function show(next: InboxLayout) {
    layout = next;
    setPref('inboxLayout', next);
  }

  let shownOn = untrack(() => (inApp ? appTabs.active || undefined : undefined));
  $effect(() => {
    if (inApp && !shownOn) shownOn = appTabs.active || undefined;
  });
  const waitingKey = `inbox-waiting:${untrack(() => dashboard.projectId)}`;
  let waitingOnly = $state(
    unpark<boolean>(
      untrack(() => shownOn),
      waitingKey,
    ) ?? false,
  );
  const waitingPages = $derived.by(() => {
    const query = listSource.query;
    if (dashboard.viewsFit !== 'compatible' || !query || dashboard.tab !== 'inbox') return null;
    return listSource.pagesOf('inbox:waiting', questionQuery(query));
  });
  const waiting = $derived(waitingPages?.tasks ?? []);
  const waitingCount = $derived(waitingPages?.total ?? 0);

  const draftKey = `inbox-draft:${untrack(() => dashboard.projectId)}`;
  let draft = $state(
    unpark<string>(
      untrack(() => shownOn),
      draftKey,
    ) ?? '',
  );
  onDestroy(() => {
    if (draft) park(shownOn, draftKey, draft);
    if (waitingOnly) park(shownOn, waitingKey, true);
  });
  let box = $state<HTMLTextAreaElement>();
  let adding = $state(false);
  let problem = $state<string | null>(null);
  onMount(() => {
    const at = document.activeElement;
    if (!at || at === document.body) box?.focus();
  });

  async function add() {
    const text = draft.trim();
    if (!text || !project || adding) return;
    adding = true;
    const result = await addInboxItem(project, text);
    if (result.ok) {
      problem = null;
      draft = '';
      await dashboard.loader.reload();
    } else problem = result.message;
    adding = false;
    box?.focus();
  }

  function onboxkey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void add();
    }
  }
</script>

<div class="inbox-page" id="inbox-page">
  <form
    class="inbox-add"
    onsubmit={(e) => {
      e.preventDefault();
      void add();
    }}
  >
    <textarea
      id="inbox-add-text"
      class="inbox-add-text"
      rows="2"
      placeholder="Jot something down… (Enter adds, ⇧Enter a new line)"
      aria-label="A note for the inbox"
      bind:this={box}
      bind:value={draft}
      onkeydown={onboxkey}></textarea>
    <button type="submit" class="inbox-button primary" id="inbox-add" disabled={adding || !draft.trim()}>Add</button>
  </form>
  {#if problem}<p class="inbox-problem" role="alert" id="inbox-problem">{problem}</p>{/if}

  <div class="inbox-bar">
    <div class="inbox-layouts" role="group" aria-label="View">
      <button class="inbox-chip" id="inbox-board" aria-pressed={layout === 'board'} onclick={() => show('board')}
        >Board</button
      >
      <button class="inbox-chip" id="inbox-list" aria-pressed={layout === 'list'} onclick={() => show('list')}
        >List</button
      >
    </div>
    {#if waitingCount || waitingOnly}
      <button
        class="inbox-chip"
        id="inbox-waiting-filter"
        aria-pressed={waitingOnly}
        onclick={() => (waitingOnly = !waitingOnly)}>Waiting on you ({waitingCount})</button
      >
    {/if}
  </div>

  <!-- What other projects ask of this one (ATM-814): asked again with each load of the page -->
  {#if project}<AskedOfYou {project} refresh={dashboard.loadedAt} />{/if}

  {#if waitingOnly}
    <div class="task-grid" id="inbox-waiting">
      {#each waiting as task (task.id)}<TaskCard {task} />{:else}<p class="inbox-empty">
          No question waits on you.
        </p>{/each}
    </div>
    {#if waitingPages?.more}
      <button
        class="finished-chip list-more"
        use:loadMore={waitingPages}
        disabled={waitingPages.loading}
        onclick={() => void waitingPages?.next()}
        >{waitingPages.loading ? 'Loading…' : `Show more · ${waitingCount - waitingPages.tasks.length} left`}</button
      >
    {/if}
  {:else if layout === 'board'}
    <KanbanBoard asked={dashboard.tab === 'inbox'} />
  {:else}
    <TaskGrid asked={dashboard.tab === 'inbox'} />
  {/if}
  <!-- Empty as atm's tally of the inbox counts it (ATM-1225) -->
  {#if dashboard.loaded && dashboard.tally?.working.tasks === 0}
    <p class="inbox-empty" id="inbox-empty">
      Nothing in the inbox. Note something above: an agent turns it into tasks with you (/atm-triage-inbox).
    </p>
  {/if}
</div>

<style>
  .inbox-page {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-height: 0;
  }
  .inbox-add {
    display: flex;
    gap: var(--space-4);
    align-items: flex-start;
    max-width: 860px;
  }
  .inbox-add-text {
    flex: 1;
    min-width: 0;
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  .inbox-add-text:focus {
    outline: none;
    border-color: var(--accent);
  }
  .inbox-bar,
  .inbox-layouts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }
  .inbox-chip,
  .inbox-button {
    height: 28px;
    padding: 0 var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--surface);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .inbox-chip[aria-pressed='true'] {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .inbox-button.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .inbox-button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .inbox-empty,
  .inbox-problem {
    color: var(--text-muted);
    margin: 0;
  }
</style>
