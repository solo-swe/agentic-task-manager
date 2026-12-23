<script lang="ts">
  // The Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): every workspace on the left, in the
  // user's order (drag one, or Alt+↑/↓, to move it: the order is the switchers'), New workspace at the bottom; the one
  // selected on the right (`?w=<id>`, else the one shown), or a new, unsaved one (`?draft`). The same page in the app's
  // two layouts and the browser; its changes are the app's commands there and the server's routes here. In the app, the
  // machines under them (ATM-1042, docs/remote-projects-design.md §6), each with its route and state, the one selected
  // (`?machine=<id>`) on the right, and Add a machine (ATM-1037).
  import { workspacesOf } from '../address';
  import { inApp } from '../api/http';
  import { editWorkspace } from '../api/workspace-changes';
  import { machineName, stateWord } from '../machine-uses';
  import MachineDetail from '../machines/MachineDetail.svelte';
  import { machineLinks } from '../machines/links.svelte';
  import { machineList } from '../machines/machine-list.svelte';
  import { openAddMachine } from '../machines/target.svelte';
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
  const selectedId = $derived(at.draft || at.machine ? null : (at.selected ?? dashboard.workspace));

  // The machines, read again when the screen opens and when a machine is added; each watched while it shows, so its
  // row says its state (a Reconnect watches the new connection)
  $effect(() => {
    if (!inApp) return;
    void dashboard.workspaces;
    void machineList.load();
  });
  const machineIds = $derived(machineList.machines.map((m) => m.id).join(' '));
  $effect(() => {
    if (!inApp || !machineIds) return;
    void machineLinks.generation;
    return machineLinks.watch(machineIds.split(' '));
  });
  const selectMachine = (id: string) => {
    machineList.notice = null;
    navigate(dashboard.workspacesScreen({ machine: id }), { replace: true });
  };
  const selected = $derived(dashboard.workspaces.find((w) => w.id === selectedId) ?? null);
  const ids = $derived(dashboard.workspaces.map((w) => w.id));
  let problem = $state<string | null>(null);

  const plural = (n: number) => `${n} project${n === 1 ? '' : 's'}`;
  // Its steps stay in the workspace the window shows (its /w/<w>): a bare /workspaces would be default's (ATM-907)
  const select = (id: string) => navigate(dashboard.workspacesScreen({ selected: id }), { replace: true });

  /** Workspace `id` to its new place, then the list as it is now */
  async function move(id: string, order: { before: string | null } | null) {
    if (!order) return;
    const result = await editWorkspace(id, { order });
    problem = result.ok ? null : result.message;
    await dashboard.loader.reloadWorkspaces();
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
            <WorkspaceMark {workspace} size={26} />
            <span class="workspace-row-text">
              <span class="workspace-row-name">{workspaceName(workspace)}</span>
              <span class="workspace-row-meta">
                {plural(workspace.projects)}{#if workspace.id === dashboard.workspace}<span class="workspace-active"
                    >active</span
                  >{/if}
              </span>
            </span>
          </button>
        </li>
      {/each}
      {#if at.draft}
        <li class="selected draft" id="workspace-draft-row">
          <span class="workspace-row"
            ><span class="workspace-row-text"
              ><span class="workspace-row-name">New workspace</span>
              <span class="workspace-row-meta">not saved</span></span
            ></span
          >
        </li>
      {/if}
    </ul>
    <button
      class="workspaces-new"
      id="workspaces-new"
      disabled={at.draft}
      onclick={() => navigate(dashboard.workspacesScreen({ draft: true }))}
      ><Icon name="plus" size={14} /> New workspace</button
    >
    {#if inApp}
      <h2 class="workspaces-heading machines">Machines</h2>
      {#if machineList.machines.length}
        <ul class="workspaces-list" id="machines-list">
          {#each machineList.machines as machine (machine.id)}
            <li class:selected={machine.id === at.machine}>
              <button
                class="workspace-row machine-row"
                data-id={machine.id}
                aria-current={machine.id === at.machine ? 'true' : undefined}
                onclick={() => selectMachine(machine.id)}
              >
                <span class="machine-row-mark" data-state={machineLinks.of(machine.id)?.state.kind ?? 'none'}
                  ><Icon name="server" size={16} /></span
                >
                <span class="workspace-row-text">
                  <span class="workspace-row-name">{machineName(machine)}</span>
                  <span class="workspace-row-meta"
                    >{machine.route ?? 'ssh'} · {stateWord(machineLinks.of(machine.id)?.state)}</span
                  >
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <button class="workspaces-new" id="workspaces-add-machine" onclick={() => openAddMachine()}
        ><Icon name="plus" size={14} /> Add a machine</button
      >
    {/if}
    <p class="workspaces-hint">Drag a workspace, or Alt+↑/↓, to move it: the switcher shows them in this order.</p>
  </nav>
  <section class="workspaces-detail" aria-label="Workspace">
    {#if problem}<p class="workspaces-problem" role="alert">{problem}</p>{/if}
    {#if machineList.notice && !at.machine}
      <p class="workspaces-notice" id="machine-removed" role="status">{machineList.notice}</p>
    {/if}
    {#if at.machine && inApp}
      {#key at.machine}<MachineDetail machine={at.machine} />{/key}
    {:else if at.draft}
      <WorkspaceDraft />
    {:else if selected}
      {#key selected.id}<WorkspaceEditor
          workspace={selected}
          adding={at.adding}
          askDelete={at.deleting}
          askRemove={at.removing}
        />{/key}
    {:else}
      <p class="workspaces-none" id="workspaces-none">There is no workspace {selectedId}.</p>
    {/if}
  </section>
</div>

<style>
  /* The whole main area: the list down its left side, the workspace taking the rest */
  .workspaces-page {
    display: grid;
    flex: 1;
    grid-template-columns: 300px minmax(0, 1fr);
    min-height: 0;
  }
  @media (max-width: 720px) {
    .workspaces-page {
      grid-template-columns: 1fr;
    }
  }
  .workspaces-side {
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    padding: var(--space-7) var(--space-5);
  }
  .workspaces-detail {
    min-width: 0;
    padding: var(--space-8) var(--space-9);
  }
  .workspaces-heading {
    color: var(--text-muted);
    font-size: var(--text-xs);
    letter-spacing: 0.04em;
    margin: 0 var(--space-4) var(--space-4);
    text-transform: uppercase;
  }
  .workspaces-heading.machines {
    margin-top: var(--space-7);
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
  .workspaces-list li:hover {
    background: var(--surface2);
  }
  .workspaces-list li.selected {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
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
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    text-align: left;
    width: 100%;
  }
  .workspace-row-text {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }
  .workspace-row-name {
    font-weight: 600;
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
    margin: auto var(--space-4) 0;
    padding-top: var(--space-6);
  }
  .workspaces-problem {
    color: var(--red);
    margin: 0 0 var(--space-5);
  }
  .workspaces-none {
    color: var(--text-muted);
  }
  .workspaces-notice {
    background: var(--surface2);
    border-radius: var(--radius-md);
    margin: 0 0 var(--space-5);
    padding: var(--space-3) var(--space-4);
  }
  .machine-row-mark {
    align-items: center;
    color: var(--text-muted);
    display: inline-flex;
    justify-content: center;
    width: 26px;
  }
  .machine-row-mark[data-state='connected'] {
    color: var(--green);
  }
  .machine-row-mark[data-state='offline'],
  .machine-row-mark[data-state='reconnecting'] {
    color: var(--yellow);
  }
</style>
