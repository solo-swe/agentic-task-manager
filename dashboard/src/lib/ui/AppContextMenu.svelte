<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { appTabs } from '../app-tabs.svelte';
  import { remoteHome } from '../api/remote';
  import { openWindow } from '../api/shell';
  import { menuItems, menuTargetAt, type MenuDeps, type MenuItem, type StripMenu } from '../context-menus';
  import { topAddress } from '../tab-strip';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import { addKnownProject, editWorkspace, loadMembers, removeProject } from '../api/workspace-changes';
  import { pageActions } from '../menu-actions';
  import { namesWorkspaces } from '../address';
  import { openPage } from '../page-tabs';
  import { currentAddress, navigate } from '../navigation';
  import { dashboard } from '../state.svelte';
  import { tabActions } from '../tab-actions';
  import { closingTabs } from '../workspace-screen';
  import { projectWorkspaceItems, type ProjectMenuDeps } from '../workspaces/project-menu';
  import { workspaceItems } from '../workspaces/workspace-menu';

  const tabs = tabActions();
  const plain = (result: { ok: true } | { ok: false; message: string }) =>
    result.ok ? { ok: true as const } : { ok: false as const, message: result.message };
  const projectDeps: ProjectMenuDeps = {
    workspaces: () => dashboard.workspaces,
    current: () => dashboard.workspace,
    listed: (id) =>
      dashboard.projectsLoaded
        ? (dashboard.projects.find((p) => p.id === id)?.name ?? null)
        : (dashboard.nameOf(id) ?? id),
    add: async (to, from, project) => plain(await addKnownProject(to, from, project)),
    remove: async (from, project) => {
      const result = await removeProject(from, project);
      if (result.ok) {
        const { open, pinned } = closingTabs(appTabs.tabs, from, project);
        for (const tab of [...open, ...pinned]) tabs.close(tab.id);
      }
      return plain(result);
    },
    findListing: async (project) => {
      for (const w of dashboard.workspaces) {
        if (w.id === dashboard.workspace) continue;
        if ((await loadMembers(w.id)).some((m) => m.id === project && !m.missing)) return w.id;
      }
      return null;
    },
    go: (address) => openPage(address, namesWorkspaces),
    changed: async () => {
      await dashboard.loader.reloadWorkspaces();
      void dashboard.loader.reload();
    },
    refused: (message) => (dashboard.workspaceNotice = message),
    remote: (id) => {
      const home = remoteHome(id);
      return home
        ? { machineName: home.machineName, path: dashboard.projects.find((p) => p.id === id)?.path ?? '' }
        : null;
    },
    copy: (text) => void pageActions.copy(text),
  };
  const stripMenu: StripMenu = {
    newTabRight: (id) => {
      tabs.select(id);
      tabs.duplicate(topAddress(currentAddress(), dashboard.crumbSources));
    },
    reopen: () => tabs.reopen(),
    canReopen: () => appTabs.canReopen,
  };
  const deps: MenuDeps = {
    tabs: () => appTabs.tabs,
    go: (address) => navigate(address),
    openTab: (address, background) => tabs.open(address, background),
    duplicateTab: (address) => tabs.duplicate(address),
    closeTab: (id) => tabs.close(id),
    openWindow,
    pinTab: (id: string, pinned: boolean) => tabs.place(id, pinned),
    get freezeTab() {
      return featureOn(customization.value, 'frozen_tabs') && !dashboard.zoomShell
        ? (id: string, frozen: boolean) => tabs.freeze(id, frozen)
        : undefined;
    },
    get strip() {
      return dashboard.zoomShell ? stripMenu : undefined;
    },
    projectItems: (id) => projectWorkspaceItems(id, projectDeps, (at) => dashboard.workspacesScreen(at)),
    workspaceItems: (id) =>
      workspaceItems(id, {
        ids: () => dashboard.workspaces.map((w) => w.id),
        screen: (on, deleting) => dashboard.openWorkspaces(deleting ? { selected: on, deleting } : { selected: on }),
        move: (on, order) =>
          void editWorkspace(on, { order }).then(async (result) => {
            dashboard.workspaceNotice = result.ok ? null : result.message;
            await dashboard.loader.reloadWorkspaces();
          }),
      }),
    copy: pageActions.copy,
    canGo: (delta) => appTabs.canGo(delta),
    back: pageActions.back,
    forward: pageActions.forward,
    reload: pageActions.reload,
  };

  let open = $state(false);
  let items = $state<MenuItem[]>([]);
  let at = $state({ x: 0, y: 0 });
  const anchor = {
    getBoundingClientRect: () => DOMRect.fromRect({ x: at.x, y: at.y, width: 0, height: 0 }),
  };

  function oncontextmenu(e: MouseEvent) {
    if (e.defaultPrevented) return;
    const target = menuTargetAt(e.target as Element | null, currentAddress(), getSelection()?.toString() ?? '');
    const listed = menuItems(target, deps);
    if (listed.length === 0) return;
    e.preventDefault();
    at = { x: e.clientX, y: e.clientY };
    items = listed;
    open = true;
  }
</script>

<svelte:window {oncontextmenu} />

<!-- A menu's items; one with items of its own is a submenu (▸), opened beside it (ATM-845) -->
{#snippet list(entries: MenuItem[])}
  {#each entries as item (item.id)}
    {#if item.separated}<div class="app-context-separator" role="separator"></div>{/if}
    {#if item.items}
      <DropdownMenu.Sub>
        <DropdownMenu.SubTrigger disabled={item.disabled}>
          {#snippet child({ props: entry })}
            <div {...entry} class="app-context-item app-context-sub" data-item={item.id}>
              {item.label}<span class="app-context-chevron" aria-hidden="true">▸</span>
            </div>
          {/snippet}
        </DropdownMenu.SubTrigger>
        <DropdownMenu.SubContent sideOffset={4}>
          {#snippet child({ props: sub, wrapperProps })}
            <div {...wrapperProps} class="app-context-layer">
              <div {...sub} class="app-context-menu" data-menu={item.id}>{@render list(item.items ?? [])}</div>
            </div>
          {/snippet}
        </DropdownMenu.SubContent>
      </DropdownMenu.Sub>
    {:else}
      <DropdownMenu.Item disabled={item.disabled} onSelect={item.run}>
        {#snippet child({ props: entry })}
          <div {...entry} class="app-context-item" data-item={item.id}>{item.label}</div>
        {/snippet}
      </DropdownMenu.Item>
    {/if}
  {/each}
{/snippet}

<DropdownMenu.Root bind:open>
  <DropdownMenu.Portal>
    <DropdownMenu.Content customAnchor={anchor} side="bottom" align="start" preventScroll={false} aria-label="Menu">
      {#snippet child({ props, wrapperProps })}
        <div {...wrapperProps} class="app-context-layer">
          <div {...props} class="app-context-menu" id="app-context-menu">
            {@render list(items)}
          </div>
        </div>
      {/snippet}
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>

<style>
  /* As the history arrows' lists (HistoryArrows.svelte) */
  .app-context-menu {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: 0 8px 24px color-mix(in srgb, var(--overlay) 60%, transparent);
    display: flex;
    flex-direction: column;
    min-width: 200px;
    padding: var(--space-2);
  }
  /* Above every layer, the sidebar's (30), the details panel's (100) and the sheets' (110) too: it opens over whatever
     was right-clicked. On the wrapper Bits UI positions, whose inline z-index it leaves at auto (ATM-1107: the menu was
     under the sidebar it opened from), so only !important outranks it */
  .app-context-layer {
    z-index: 200 !important;
  }
  .app-context-item {
    border-radius: var(--radius-sm);
    color: var(--text);
    cursor: default;
    font-size: var(--text-sm);
    padding: var(--space-2) var(--space-4);
    white-space: nowrap;
  }
  .app-context-item[data-highlighted] {
    background: var(--surface2);
  }
  .app-context-item[data-disabled] {
    color: var(--text-muted);
    opacity: 0.6;
  }
  /* A submenu's item: its ▸ at the end */
  .app-context-sub {
    align-items: center;
    display: flex;
    gap: var(--space-6);
    justify-content: space-between;
  }
  .app-context-sub[data-state='open'] {
    background: var(--surface2);
  }
  .app-context-chevron {
    color: var(--text-muted);
  }
  .app-context-separator {
    border-top: 1px solid var(--border);
    margin: var(--space-2) 0;
  }
</style>
