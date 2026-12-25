<script lang="ts">
  import { untrack } from 'svelte';
  import { addInboxItem } from '../api/task-edits';
  import { getPref, setPref } from '../prefs';
  import { currentAddress, navigate } from '../navigation';
  import { addedItemAddress, addedItemId, isMoreKey, isQuickAddKey, startingProject } from '../quick-add';
  import { dashboard } from '../state.svelte';
  import Dialog from '../ui/Dialog.svelte';

  const open = $derived(dashboard.dialog === 'quick-add');
  const projects = $derived(dashboard.projects.filter((p) => !p.missing));

  let project = $state<string | null>(null);
  let text = $state('');
  let adding = $state(false);
  let problem = $state<string | null>(null);
  let box = $state<HTMLTextAreaElement>();

  let wasOpen = false;
  $effect(() => {
    if (open && !wasOpen) {
      untrack(() => {
        project = startingProject(dashboard.projects, getPref('quickAddProject', ''), dashboard.projectId);
        problem = null;
      });
    }
    wasOpen = open;
  });

  function onwindowkey(e: KeyboardEvent) {
    if (dashboard.dialog || !isQuickAddKey(e)) return;
    e.preventDefault();
    dashboard.openDialog('quick-add');
  }

  /** Add what is typed; with `more` (More…, ATM-1269), then open the new item's details in Edit mode */
  async function add(more = false) {
    const item = text.trim();
    if (!item || !project || adding) return;
    adding = true;
    const result = await addInboxItem(project, item);
    adding = false;
    if (!result.ok) {
      problem = result.message;
      box?.focus();
      return;
    }
    const added = project;
    setPref('quickAddProject', added);
    text = '';
    problem = null;
    dashboard.closeDialog();
    const id = more ? addedItemId(result.body) : null;
    if (id) {
      dashboard.editOnOpen = id;
      navigate(addedItemAddress(currentAddress(), added, id));
    }
    if (added === dashboard.projectId) await dashboard.loader.reload();
  }

  function onboxkey(e: KeyboardEvent) {
    if (isMoreKey(e)) {
      e.preventDefault();
      void add(true);
    } else if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void add();
    }
  }
</script>

<svelte:window onkeydown={onwindowkey} />

<Dialog id="quick-add" title="Add to the inbox" {open} onclose={() => dashboard.closeDialog()} focus={() => box}>
  {#if projects.length}
    <div class="quick-add-bar">
      <label class="quick-add-project"
        >Project
        <select id="quick-add-project" bind:value={project}>
          {#each projects as p (p.id)}<option value={p.id}>{p.name || p.id}</option>{/each}
        </select>
      </label>
      <span class="quick-add-hint">Enter adds · ⇧Enter a new line · ⌘Enter (Ctrl+Enter) More… · Esc closes</span>
    </div>
    <textarea
      id="quick-add-text"
      class="quick-add-text"
      rows="3"
      placeholder="Jot something down…"
      aria-label="A note for the inbox"
      bind:this={box}
      bind:value={text}
      onkeydown={onboxkey}></textarea>
    {#if problem}<p class="quick-add-problem" role="alert" id="quick-add-problem">{problem}</p>{/if}
    <div class="quick-add-actions">
      <button
        class="quick-add-more"
        id="quick-add-more"
        title="Add it, then go on writing in its details"
        disabled={!text.trim() || adding}
        onclick={() => void add(true)}>More…</button
      >
    </div>
  {:else}
    <p class="quick-add-none" id="quick-add-none">No project to add to yet: add one on the Workspaces page.</p>
  {/if}
</Dialog>

<style>
  .quick-add-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    margin-bottom: var(--space-4);
  }
  .quick-add-project {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    font-size: var(--text-sm);
    color: var(--text-muted);
  }
  .quick-add-project select {
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
  }
  .quick-add-hint,
  .quick-add-none,
  .quick-add-problem {
    font-size: var(--text-sm);
    color: var(--text-muted);
    margin: 0;
  }
  .quick-add-problem {
    color: var(--red);
    margin-top: var(--space-3);
  }
  .quick-add-text {
    width: 100%;
    box-sizing: border-box;
    padding: var(--space-4) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    resize: vertical;
  }
  .quick-add-text:focus {
    outline: none;
    border-color: var(--accent);
  }
  .quick-add-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-4);
  }
  .quick-add-more {
    padding: var(--space-2) var(--space-5);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    cursor: pointer;
  }
  .quick-add-more:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
