<script lang="ts">
  // The sidebar's workspace switcher in the tab-focused layout (ATM-843, docs/workspaces-sidebar-design.md §4): a row of
  // marks at the sidebar's bottom, one per workspace in their order (its emoji, or its initial on its color), the
  // current one filled, its name and project count under the row. Pointing at a mark names it and says what waits on
  // the user there. A click switches to it (the window shows that workspace's tabs, ATM-842); `+` opens the Workspaces
  // screen on a new one; those that don't fit are in `⋯`. A right-click: Edit workspace…, Move left / right, Delete
  // workspace… (never `default`). The sidebar's sideways swipe switches too (Sidebar.svelte).
  import { DropdownMenu } from 'bits-ui';
  import { workspacesPage } from '../address';
  import { editWorkspace } from '../api/workspace-changes';
  import type { WorkspaceEntry } from '../load';
  import { navigate } from '../navigation';
  import { needsYou } from '../projects';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import WorkspaceMark, { workspaceName } from '../ui/WorkspaceMark.svelte';
  import { stepOrder } from '../workspace-screen';
  import { fitting, markTitle, splitRow, waitingIn } from './switcher';

  /** The row's width, in pixels: the sidebar's, less its padding */
  let { width }: { width: number } = $props();

  const ids = $derived(dashboard.workspaces.map((w) => w.id));
  const current = $derived(
    dashboard.workspaces.find((w) => w.id === dashboard.workspace) ?? { id: dashboard.workspace, projects: 0 },
  );
  const row = $derived(splitRow(dashboard.workspaces, dashboard.workspace, fitting(ids.length, width)));
  const plural = (n: number) => `${n} project${n === 1 ? '' : 's'}`;

  // What waits on the user in each workspace: the one shown from its projects as the page has them, the others read
  // when the pointer comes to the row (another workspace's work isn't lost from view)
  let others = $state.raw(new Map<string, number>());
  const waiting = (id: string) =>
    id === dashboard.workspace ? dashboard.projects.reduce((n, p) => n + needsYou(p), 0) : others.get(id);
  let reading = false;
  async function readWaiting() {
    if (reading) return;
    reading = true;
    try {
      const read = await Promise.all(
        ids.filter((id) => id !== dashboard.workspace).map(async (id) => [id, await waitingIn(id)] as const),
      );
      others = new Map(read);
    } finally {
      reading = false;
    }
  }

  const switchTo = (id: string) => {
    if (id !== dashboard.workspace) dashboard.openWorkspace(id);
  };

  // The right-click menu, at the point clicked
  let menuOpen = $state(false);
  let menuFor = $state<WorkspaceEntry | null>(null);
  let at = $state({ x: 0, y: 0 });
  const anchor = {
    getBoundingClientRect: () => DOMRect.fromRect({ x: at.x, y: at.y, width: 0, height: 0 }),
  };
  function oncontextmenu(e: MouseEvent, workspace: WorkspaceEntry) {
    // The window's own menu (ui/AppContextMenu) leaves a click answered here alone
    e.preventDefault();
    at = { x: e.clientX, y: e.clientY };
    menuFor = workspace;
    menuOpen = true;
  }
  /** Its items: Edit workspace… (the screen, on it), Move left / right, Delete workspace… (the screen, asking; never
   * `default`) */
  const menuItems = $derived.by(() => {
    const target = menuFor;
    if (!target) return [];
    const index = ids.indexOf(target.id);
    const items = [
      {
        id: 'edit',
        label: 'Edit workspace…',
        disabled: false,
        run: () => navigate(workspacesPage({ selected: target.id })),
      },
      { id: 'left', label: 'Move left', disabled: index <= 0, run: () => void move(target.id, -1) },
      {
        id: 'right',
        label: 'Move right',
        disabled: index < 0 || index >= ids.length - 1,
        run: () => void move(target.id, 1),
      },
    ];
    if (target.id !== 'default')
      items.push({
        id: 'delete',
        label: 'Delete workspace…',
        disabled: false,
        run: () => navigate(workspacesPage({ selected: target.id, deleting: true })),
      });
    return items;
  });
  let problem = $state<string | null>(null);
  async function move(id: string, step: 1 | -1) {
    const order = stepOrder(ids, id, step);
    if (!order) return;
    const result = await editWorkspace(id, { order });
    problem = result.ok ? null : result.message;
    await dashboard.reloadWorkspaces();
  }
</script>

{#snippet mark(workspace: WorkspaceEntry)}
  {@const isCurrent = workspace.id === dashboard.workspace}
  <button
    class="sidebar-workspace"
    class:current={isCurrent}
    data-id={workspace.id}
    aria-current={isCurrent ? 'true' : undefined}
    aria-label={markTitle(workspaceName(workspace), waiting(workspace.id))}
    title={markTitle(workspaceName(workspace), waiting(workspace.id))}
    onclick={() => switchTo(workspace.id)}
    oncontextmenu={(e) => oncontextmenu(e, workspace)}
  >
    <WorkspaceMark {workspace} size={22} />
    {#if waiting(workspace.id)}<span class="sidebar-workspace-dot" aria-hidden="true"></span>{/if}
  </button>
{/snippet}

<div class="sidebar-workspaces" id="sidebar-workspaces">
  <div class="sidebar-workspace-row" role="toolbar" aria-label="Workspaces" tabindex="-1" onpointerenter={readWaiting}>
    {#each row.shown as workspace (workspace.id)}
      {@render mark(workspace)}
    {/each}
    {#if row.more.length}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger>
          {#snippet child({ props })}
            <button
              {...props}
              class="sidebar-workspace sidebar-workspace-more"
              id="sidebar-workspace-more"
              title="{row.more.length} more"
              aria-label="{row.more.length} more workspaces"><Icon name="ellipsis" size={16} /></button
            >
          {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content side="top" align="end" preventScroll={false} aria-label="More workspaces">
            {#snippet child({ props, wrapperProps })}
              <div {...wrapperProps}>
                <div {...props} class="menu sidebar-workspace-menu" id="sidebar-workspace-more-menu">
                  {#each row.more as workspace (workspace.id)}
                    <DropdownMenu.Item onSelect={() => switchTo(workspace.id)}>
                      {#snippet child({ props: entry })}
                        <div
                          {...entry}
                          class="workspace-option"
                          data-id={workspace.id}
                          oncontextmenu={(e) => oncontextmenu(e, workspace)}
                        >
                          <WorkspaceMark {workspace} size={16} />
                          <span class="workspace-option-name">{workspaceName(workspace)}</span>
                          <span class="workspace-option-count">{plural(workspace.projects)}</span>
                        </div>
                      {/snippet}
                    </DropdownMenu.Item>
                  {/each}
                </div>
              </div>
            {/snippet}
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
    {/if}
    <button
      class="sidebar-workspace sidebar-workspace-new"
      id="sidebar-workspace-new"
      title="New workspace"
      aria-label="New workspace"
      onclick={() => navigate(workspacesPage({ draft: true }))}><Icon name="plus" size={16} /></button
    >
  </div>
  <p class="sidebar-workspace-caption" id="sidebar-workspace-caption">
    <span class="sidebar-workspace-name">{workspaceName(current)}</span> · {plural(current.projects)}
  </p>
  {#if problem}<p class="sidebar-workspace-problem" role="alert">{problem}</p>{/if}
</div>

<DropdownMenu.Root bind:open={menuOpen}>
  <DropdownMenu.Portal>
    <DropdownMenu.Content customAnchor={anchor} side="top" align="start" preventScroll={false} aria-label="Workspace">
      {#snippet child({ props, wrapperProps })}
        <div {...wrapperProps}>
          <div {...props} class="menu sidebar-workspace-menu" id="sidebar-workspace-menu">
            {#each menuItems as item (item.id)}
              <DropdownMenu.Item disabled={item.disabled} onSelect={item.run}>
                {#snippet child({ props: entry })}
                  <div {...entry} class="workspace-option" data-item={item.id}>{item.label}</div>
                {/snippet}
              </DropdownMenu.Item>
            {/each}
          </div>
        </div>
      {/snippet}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
  .sidebar-workspaces {
    border-top: 1px solid var(--border);
    margin-top: var(--space-3);
    padding: var(--space-3) var(--space-2) 0;
  }
  .sidebar-workspace-row {
    align-items: center;
    display: flex;
    gap: var(--space-2);
  }
  .sidebar-workspace {
    align-items: center;
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius-md);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    height: 28px;
    justify-content: center;
    padding: 0;
    position: relative;
    width: 28px;
  }
  .sidebar-workspace:hover {
    background: var(--surface);
  }
  /* The current one, filled */
  .sidebar-workspace.current {
    background: var(--surface);
    border-color: var(--border);
  }
  .sidebar-workspace-dot {
    background: var(--accent);
    border-radius: 50%;
    height: 6px;
    position: absolute;
    right: 1px;
    top: 1px;
    width: 6px;
  }
  .sidebar-workspace-caption {
    color: var(--text-muted);
    font-size: var(--text-xs);
    margin: var(--space-2) 0 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sidebar-workspace-name {
    color: var(--text);
    font-weight: 600;
  }
  .sidebar-workspace-problem {
    color: var(--red);
    font-size: var(--text-xs);
    margin: var(--space-2) 0 0;
  }
</style>
