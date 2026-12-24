<script lang="ts">
  // The Inbox page (docs/inbox-as-tasks-design.md §5, ATM-1172): the inbox collection's board and list, the Tasks
  // page's views over its items (the page holds them while this tab is shown: the state's `collection`), with the
  // Tasks page's filters and search. Its columns are the inbox's statuses, Discarded behind Show skipped as skipped
  // tasks are. Above them the quick-add box: Enter adds an item as a card in Created, ⇧Enter a new line, and the box
  // keeps the focus (its draft kept on its tab). *Waiting on you* lists the items with a question for you; *Asked of
  // you* what other projects ask about what this one left there.
  import { onDestroy, onMount, untrack } from 'svelte';
  import { inApp } from '../api/http';
  import { addInboxItem } from '../api/task-edits';
  import { appTabs } from '../app-tabs.svelte';
  import { conversationMark } from '../conversation';
  import KanbanBoard from '../kanban/KanbanBoard.svelte';
  import { getPref, setPref } from '../prefs';
  import { dashboard } from '../state.svelte';
  import { park, unpark } from '../tab-parked';
  import TaskCard from '../tasks/TaskCard.svelte';
  import TaskGrid from '../tasks/TaskGrid.svelte';
  import { listSource } from '../tasks/list-source.svelte';
  import { loadMore } from '../tasks/load-more';
  import AskedOfYou from './AskedOfYou.svelte';

  type InboxLayout = 'board' | 'list';
  const project = $derived(dashboard.projectId);

  /** The board or the list, remembered per browser */
  let layout = $state<InboxLayout>(getPref('inboxLayout', 'board') === 'list' ? 'list' : 'board');
  function show(next: InboxLayout) {
    layout = next;
    setPref('inboxLayout', next);
  }

  // Waiting on you: the items whose conversation has a question for you, among those the filters keep: asked of atm
  // as a query of its own (ATM-1240, `question_for_you`), its count the answer's; where the views aren't paged yet (a
  // remote project, worktrees: ATM-1218), the loaded items
  let waitingOnly = $state(false);
  const waitingPages = $derived.by(() => {
    const query = listSource.query;
    if (!dashboard.pagedViews || !query || dashboard.tab !== 'inbox') return null;
    const asked = new URLSearchParams(query);
    asked.set('question_for_you', 'true');
    return listSource.pagesOf('inbox:waiting', asked);
  });
  const waiting = $derived(
    waitingPages ? waitingPages.tasks : dashboard.filtered.filter((t) => conversationMark(t) === 'for-you'),
  );
  const waitingCount = $derived(waitingPages ? (waitingPages.total ?? 0) : waiting.length);

  // The quick-add box: its draft kept on its tab (docs/tabs-and-navigation-design.md §4.2), the first tab it is shown
  // on (the app's first page is made before its tabs are started)
  let shownOn = untrack(() => (inApp ? appTabs.active || undefined : undefined));
  $effect(() => {
    if (inApp && !shownOn) shownOn = appTabs.active || undefined;
  });
  const draftKey = 'inbox-draft';
  let draft = $state(
    unpark<string>(
      untrack(() => shownOn),
      draftKey,
    ) ?? '',
  );
  onDestroy(() => {
    if (draft) park(shownOn, draftKey, draft);
  });
  let box = $state<HTMLTextAreaElement>();
  let adding = $state(false);
  let problem = $state<string | null>(null);
  // Focused when the page opens, unless the focus is somewhere already (the tabs, walked with the arrow keys)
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
