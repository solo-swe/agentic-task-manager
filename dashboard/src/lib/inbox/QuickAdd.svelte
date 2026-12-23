<script lang="ts">
  // The quick add (ATM-1173, docs/inbox-as-tasks-design.md §5.1): `q`, on any page, opens a small dialog to jot an item
  // down in a project's inbox (in the app also File ▸ Add to Inbox… and its system-wide shortcut, Settings ▸ General). The picker starts on the project it last added to (remembered in this browser), the
  // box has the focus; Enter adds the item (its first line its name) through the inbox's own add, and closes; ⇧Enter
  // is a new line, Esc closes. A draft not added stays for the next time it opens.
  import { untrack } from 'svelte';
  import { addInboxItem } from '../api/task-edits';
  import { getPref, setPref } from '../prefs';
  import { isQuickAddKey, startingProject } from '../quick-add';
  import { dashboard } from '../state.svelte';
  import Dialog from '../ui/Dialog.svelte';

  const open = $derived(dashboard.dialog === 'quick-add');
  const projects = $derived(dashboard.projects.filter((p) => !p.missing));

  let project = $state<string | null>(null);
  let text = $state('');
  let adding = $state(false);
  let problem = $state<string | null>(null);
  let box = $state<HTMLTextAreaElement>();

  // Each time it opens (`q`, the app's menu or its system-wide shortcut): on the project to start from, no problem left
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

  async function add() {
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
    setPref('quickAddProject', project);
    text = '';
    problem = null;
    dashboard.closeDialog();
    // The page shows that project: it shows the new item
    if (project === dashboard.projectId) await dashboard.loader.reload();
  }

  function onboxkey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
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
      <span class="quick-add-hint">Enter adds · ⇧Enter a new line · Esc closes</span>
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
</style>
