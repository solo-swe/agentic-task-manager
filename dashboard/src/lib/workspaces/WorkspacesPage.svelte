<script lang="ts">
  // The Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): every workspace on the left, in the
  // user's order (drag one, or Alt+↑/↓, to move it: the order is the switchers'), New workspace at the bottom; the one
  // selected on the right (`?w=<id>`, else the one shown), or a new, unsaved one (`?draft`). The same page in the app's
  // two layouts and the browser; its changes are the app's commands there and the server's routes here.
  import { workspacesOf, workspacesPage } from '../address';
  import { editWorkspace } from '../api/workspace-changes';
  import { navigate } from '../navigation';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import WorkspaceMark, { workspaceName } from '../ui/WorkspaceMark.svelte';
  import { dropOrder, stepOrder } from '../workspace-screen';
  import WorkspaceDraft from './WorkspaceDraft.svelte';
  import WorkspaceEditor from './WorkspaceEditor.svelte';

  /** The page's address (the layout's, from the router) */
  let { address }: { address: string } = $props();

  const at = $derived(workspacesOf(address));
  const selectedId = $derived(at.draft ? null : (at.selected ?? dashboard.workspace));
  const selected = $derived(dashboard.workspaces.find((w) => w.id === selectedId) ?? null);
  const ids = $derived(dashboard.workspaces.map((w) => w.id));
  let problem = $state<string | null>(null);

  const plural = (n: number) => `${n} project${n === 1 ? '' : 's'}`;
  const select = (id: string) => navigate(workspacesPage({ selected: id }), { replace: true });

  /** Workspace `id` to its new place, then the list as it is now */
  async function move(id: string, order: { before: string | null } | null) {
    if (!order) return;
    const result = await editWorkspace(id, { order });
    problem = result.ok ? null : result.message;
    await dashboard.reloadWorkspaces();
  }

  // Dragging: the one picked up, and the one it is over
  let dragging = $state<string | null>(null);
  let over = $state<string | null>(null);
  function onkeydown(e: KeyboardEvent, id: string) {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    e.preventDefault();
    void move(id, stepOrder(ids, id, e.key === 'ArrowUp' ? -1 : 1)).then(() =>
      document.querySelector<HTMLElement>(`.workspace-row[data-id="${CSS.escape(id)}"]`)?.focus(),
    );
  }
</script>

<div class="workspaces-page" id="workspaces-page">
  <nav class="workspaces-side" aria-label="Workspaces">
    <h2 class="workspaces-heading">Workspaces</h2>
    <ul class="workspaces-list" id="workspaces-list">
      {#each dashboard.workspaces as workspace (workspace.id)}
        <li
          class:selected={workspace.id === selectedId}
          class:dragging={dragging === workspace.id}
          class:over={over === workspace.id && dragging !== workspace.id}
          draggable="true"
          ondragstart={(e) => {
            dragging = workspace.id;
            e.dataTransfer?.setData('text/plain', workspace.id);
            if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
          }}
          ondragover={(e) => {
            if (!dragging) return;
            e.preventDefault();
            over = workspace.id;
          }}
          ondragleave={() => (over = over === workspace.id ? null : over)}
          ondrop={(e) => {
            e.preventDefault();
            const moved = dragging;
            dragging = over = null;
            if (moved) void move(moved, dropOrder(ids, moved, workspace.id));
          }}
          ondragend={() => (dragging = over = null)}
        >
          <button
            class="workspace-row"
            data-id={workspace.id}
            aria-current={workspace.id === selectedId ? 'true' : undefined}
            title="Alt+↑ or Alt+↓ moves it"
            onclick={() => select(workspace.id)}
            onkeydown={(e) => onkeydown(e, workspace.id)}
          >
            <WorkspaceMark {workspace} size={20} />
            <span class="workspace-row-name">{workspaceName(workspace)}</span>
            <span class="workspace-row-meta">
              {plural(workspace.projects)}{#if workspace.id === dashboard.workspace}<span class="workspace-active"
                  >active</span
                >{/if}
            </span>
          </button>
        </li>
      {/each}
      {#if at.draft}
        <li class="selected draft" id="workspace-draft-row">
          <span class="workspace-row"
            ><span class="workspace-row-name">New workspace</span>
            <span class="workspace-row-meta">not saved</span></span
          >
        </li>
      {/if}
    </ul>
    <button
      class="workspaces-new"
      id="workspaces-new"
      disabled={at.draft}
      onclick={() => navigate(workspacesPage({ draft: true }))}><Icon name="plus" size={14} /> New workspace</button
    >
    <p class="workspaces-hint">Drag a workspace to move it: the switcher shows them in this order.</p>
  </nav>
  <section class="workspaces-detail" aria-label="Workspace">
    {#if problem}<p class="workspaces-problem" role="alert">{problem}</p>{/if}
    {#if at.draft}
      <WorkspaceDraft />
    {:else if selected}
      {#key selected.id}<WorkspaceEditor workspace={selected} adding={at.adding} />{/key}
    {:else}
      <p class="workspaces-none" id="workspaces-none">There is no workspace {selectedId}.</p>
    {/if}
  </section>
</div>

<style>
  .workspaces-page {
    display: grid;
    gap: var(--space-8);
    grid-template-columns: minmax(200px, 260px) minmax(0, 1fr);
    margin: 0 auto;
    max-width: 1100px;
    padding: var(--space-8);
  }
  @media (max-width: 720px) {
    .workspaces-page {
      grid-template-columns: 1fr;
    }
  }
  .workspaces-heading {
    font-size: var(--text-sm);
    margin: 0 0 var(--space-4);
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .workspaces-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    list-style: none;
    margin: 0 0 var(--space-5);
    padding: 0;
  }
  .workspaces-list li {
    border: 1px solid transparent;
    border-radius: var(--radius-md);
  }
  .workspaces-list li.selected {
    background: var(--surface2);
    border-color: var(--border);
  }
  .workspaces-list li.dragging {
    opacity: 0.5;
  }
  .workspaces-list li.over {
    border-top-color: var(--accent);
  }
  .workspace-row {
    align-items: center;
    background: none;
    border: none;
    color: var(--text);
    cursor: pointer;
    display: flex;
    font: inherit;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    text-align: left;
    width: 100%;
  }
  .workspace-row-name {
    flex: 1;
    font-weight: 600;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .workspace-row-meta {
    color: var(--text-muted);
    font-size: var(--text-xs);
    white-space: nowrap;
  }
  .workspace-active {
    color: var(--accent);
    margin-left: var(--space-2);
  }
  .workspaces-new {
    align-items: center;
    background: none;
    border: 1px dashed var(--border);
    border-radius: var(--radius-md);
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    font: inherit;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    width: 100%;
  }
  .workspaces-new:hover:not(:disabled) {
    border-color: var(--accent);
    color: var(--text);
  }
  .workspaces-hint {
    color: var(--text-muted);
    font-size: var(--text-xs);
    margin: var(--space-4) 0 0;
  }
  .workspaces-problem {
    color: var(--red);
    margin: 0 0 var(--space-5);
  }
  .workspaces-none {
    color: var(--text-muted);
  }
</style>
