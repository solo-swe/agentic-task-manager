<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { appTabs } from '../../app-tabs.svelte';
  import { firstProjectTab } from '../../customization';
  import { customization } from '../../customization.svelte';
  import { tabTitle } from '../../places';
  import { tabNaming } from '../../sidebar-look';
  import { dashboard } from '../../state.svelte';
  import { tabActions } from '../../tab-actions';
  import Icon from '../../ui/Icon.svelte';

  const tabs = tabActions();

  const open = $derived(appTabs.shown.filter((t) => !t.pinned && t.home === undefined));

  function naming(id: string) {
    const listed = dashboard.projects.find((p) => p.id === id);
    const named = listed ? { key: listed.summary?.key, name: dashboard.nameOf(id) ?? listed.name } : undefined;
    return tabNaming(named, dashboard.sidebarProjectName);
  }
  const shownOf = (address: string) => tabTitle(address, naming, firstProjectTab(customization.value));
</script>

<!-- The zoom shell's open tabs (ATM-1423, docs/zoom-shell-design.md §8): with no sidebar, its Open section as a menu at
     the bar's right end; View ▸ Show Sidebar's key opens it -->
{#if open.length}
  <DropdownMenu.Root bind:open={dashboard.openTabsOpen}>
    <DropdownMenu.Trigger>
      {#snippet child({ props })}
        <button {...props} class="open-tabs" id="open-tabs" title="Open tabs" aria-label="{open.length} open tabs"
          ><Icon name="layers" size={13} />{open.length}</button
        >
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
      <DropdownMenu.Content side="bottom" align="end" sideOffset={4} preventScroll={false} aria-label="Open tabs">
        {#snippet child({ props, wrapperProps })}
          <div {...wrapperProps}>
            <div {...props} class="menu open-tabs-menu" id="open-tabs-menu">
              {#each open as tab (tab.id)}
                {@const shown = shownOf(tab.address)}
                <DropdownMenu.Item onSelect={() => tabs.select(tab.id)}>
                  {#snippet child({ props: item })}
                    <div {...item} class="open-tab" class:current={tab.id === appTabs.active} data-tab={tab.id}>
                      <Icon name={shown.icon} size={14} /><span class="open-tab-title">{shown.title}</span>
                      <button
                        class="open-tab-close"
                        aria-label="Close {shown.title}"
                        title="Close"
                        onpointerdown={(e) => e.stopPropagation()}
                        onclick={(e) => {
                          e.stopPropagation();
                          tabs.close(tab.id);
                        }}><Icon name="x" size={12} /></button
                      >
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

<style>
  .open-tabs {
    align-items: center;
    background: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    flex: none;
    font: inherit;
    font-size: var(--text-xs);
    gap: var(--space-2);
    margin-left: var(--space-3);
    padding: 0 var(--space-4);
  }
  .open-tabs:hover,
  .open-tabs[data-state='open'] {
    background: var(--surface);
    color: var(--text);
  }
  .open-tabs-menu {
    gap: 0;
    max-height: 60vh;
    max-width: 360px;
    min-width: 220px;
    overflow-y: auto;
    padding: var(--space-2);
    position: static;
    z-index: 200;
  }
  .open-tab {
    align-items: center;
    border-radius: var(--radius-md);
    cursor: pointer;
    display: flex;
    font-size: var(--text-sm);
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
  }
  .open-tab[data-highlighted] {
    background: var(--surface2);
  }
  .open-tab.current {
    font-weight: 600;
  }
  .open-tab-title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .open-tab-close {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    padding: var(--space-1);
  }
  .open-tab-close:hover {
    background: var(--surface);
    color: var(--text);
  }
</style>
