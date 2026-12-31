<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { onMount } from 'svelte';
  import { appTabs, type AppTab } from '../../app-tabs.svelte';
  import { TAB_ID_PREFIX } from '../../context-menus';
  import { dashboard } from '../../state.svelte';
  import { tabActions } from '../../tab-actions';
  import { stripTab, topAddress } from '../../tab-strip';
  import Icon from '../../ui/Icon.svelte';

  const tabs = tabActions();
  const shownOf = (tab: AppTab) => stripTab(tab.address, dashboard.crumbSources);
  const all = $derived(appTabs.shown);

  let strip: HTMLElement;
  $effect(() => {
    const active = appTabs.active;
    strip
      ?.querySelector(`[data-tab="${CSS.escape(active)}"]`)
      ?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  });

  function newTab() {
    tabs.duplicate(topAddress(dashboard.address, dashboard.crumbSources));
  }

  function onauxclick(e: MouseEvent, tab: AppTab) {
    if (e.button !== 1 || tab.pinned) return;
    e.preventDefault();
    tabs.close(tab.id);
  }

  const THRESHOLD = 5;
  let press: { id: string; x: number; pointer: number } | null = null;
  let dragged = $state<string | null>(null);
  let over = $state<number | null>(null);
  let justDragged = false;

  function dropAt(x: number, y: number): number | null {
    const hit = document.elementFromPoint(x, y)?.closest<HTMLElement>('.strip-tab');
    if (!hit || !strip.contains(hit)) return null;
    const index = all.findIndex((t) => t.id === hit.dataset.tab);
    if (index < 0) return null;
    const box = hit.getBoundingClientRect();
    return index + (x > box.left + box.width / 2 ? 1 : 0);
  }

  function onpointerdown(e: PointerEvent, tab: AppTab) {
    if (e.button !== 0) return;
    justDragged = false;
    press = { id: tab.id, x: e.clientX, pointer: e.pointerId };
    window.addEventListener('pointermove', onpointermove);
    window.addEventListener('pointerup', onpointerup);
    window.addEventListener('pointercancel', onpointerup);
  }
  function stopFollowing() {
    window.removeEventListener('pointermove', onpointermove);
    window.removeEventListener('pointerup', onpointerup);
    window.removeEventListener('pointercancel', onpointerup);
  }
  onMount(() => () => stopFollowing());
  function onpointermove(e: PointerEvent) {
    if (!press || e.pointerId !== press.pointer) return;
    if (dragged === null && Math.abs(e.clientX - press.x) < THRESHOLD) return;
    dragged = press.id;
    over = dropAt(e.clientX, e.clientY);
  }
  function onpointerup(e: PointerEvent) {
    if (!press || e.pointerId !== press.pointer) return;
    stopFollowing();
    const [id, at] = [dragged, over];
    press = null;
    dragged = null;
    over = null;
    if (id === null) return;
    justDragged = true;
    if (at === null) return;
    const from = all.findIndex((t) => t.id === id);
    tabs.move(id, from < at ? at - 1 : at);
  }
  function onclick(tab: AppTab) {
    if (justDragged) {
      justDragged = false;
      return;
    }
    tabs.select(tab.id);
  }

  let filter = $state('');
  $effect(() => {
    if (dashboard.openTabsOpen) filter = '';
  });
  const listed = $derived(all.filter((tab) => shownOf(tab).title.toLowerCase().includes(filter.trim().toLowerCase())));
</script>

<!-- The zoom shell's tabs (docs/zoom-shell-tabs-design.md §5, ATM-1448): row 1, the window's title bar, holding
     nothing of any screen's. The pinned first, as their icons; each tab its place's icon and name, its crumbs on hover;
     a drag reorders them within their group, a middle click closes one; its menu is the right-click's -->
<div class="tab-strip-row" id="tab-strip">
  <div class="tab-strip" bind:this={strip}>
    <div class="tab-strip-tabs" role="tablist" aria-label="Tabs">
      {#each all as tab, index (tab.id)}
        {@const shown = shownOf(tab)}
        {@const current = tab.id === appTabs.active}
        <div
          class="strip-tab"
          class:current
          class:pinned={tab.pinned}
          class:dragging={dragged === tab.id}
          class:drop-before={over === index}
          class:drop-after={over === all.length && index === all.length - 1}
          data-tab={tab.id}
          title={shown.crumbs}
          role="presentation"
        >
          <button
            class="strip-tab-select"
            id="{TAB_ID_PREFIX}{tab.id}"
            role="tab"
            aria-selected={current}
            aria-label={shown.title}
            tabindex={current ? 0 : -1}
            onclick={() => onclick(tab)}
            onauxclick={(e) => onauxclick(e, tab)}
            onpointerdown={(e) => onpointerdown(e, tab)}
            ><Icon name={shown.icon} size={14} />{#if !tab.pinned}<span class="strip-tab-title">{shown.title}</span
              >{/if}</button
          >
          {#if !tab.pinned}
            <button
              class="strip-tab-close"
              aria-label="Close {shown.title}"
              title="Close"
              tabindex="-1"
              onclick={() => tabs.close(tab.id)}><Icon name="x" size={12} /></button
            >
          {/if}
        </div>
      {/each}
    </div>
    <button class="strip-button strip-new" id="tab-strip-new" title="New tab" aria-label="New tab" onclick={newTab}
      ><Icon name="plus" size={14} /></button
    >
  </div>
  <DropdownMenu.Root bind:open={dashboard.openTabsOpen}>
    <DropdownMenu.Trigger>
      {#snippet child({ props })}
        <button {...props} class="strip-button" id="tab-strip-all" title="All tabs" aria-label="All tabs"
          ><Icon name="chevron-down" size={14} /></button
        >
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Portal>
      <DropdownMenu.Content side="bottom" align="end" sideOffset={4} preventScroll={false} aria-label="All tabs">
        {#snippet child({ props, wrapperProps })}
          <div {...wrapperProps}>
            <div {...props} class="menu strip-all-menu" id="tab-strip-all-menu">
              <input
                class="strip-all-filter"
                id="tab-strip-filter"
                type="search"
                placeholder="Find a tab"
                aria-label="Find a tab"
                bind:value={filter}
                onkeydown={(e) => e.key !== 'Escape' && e.key !== 'ArrowDown' && e.stopPropagation()}
              />
              {#each listed as tab (tab.id)}
                {@const shown = shownOf(tab)}
                <DropdownMenu.Item onSelect={() => tabs.select(tab.id)}>
                  {#snippet child({ props: item })}
                    <div
                      {...item}
                      class="strip-all-tab"
                      class:current={tab.id === appTabs.active}
                      data-tab={tab.id}
                      title={shown.crumbs}
                    >
                      <Icon name={shown.icon} size={14} /><span class="strip-all-title">{shown.title}</span>
                    </div>
                  {/snippet}
                </DropdownMenu.Item>
              {:else}
                <div class="strip-all-none">No tab</div>
              {/each}
            </div>
          </div>
        {/snippet}
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  </DropdownMenu.Root>
</div>

<style>
  .tab-strip-row {
    align-items: center;
    align-self: stretch;
    display: flex;
    flex: 1 1 auto;
    gap: var(--space-1);
    min-width: 0;
  }
  .tab-strip {
    align-items: flex-end;
    align-self: stretch;
    display: flex;
    flex: 0 1 auto;
    gap: var(--space-1);
    min-width: 0;
    overflow-x: auto;
    scroll-padding-inline-end: calc(14px + 2 * var(--space-2) + var(--space-1));
    scrollbar-width: none;
  }
  .tab-strip-tabs {
    display: contents;
  }
  .tab-strip::-webkit-scrollbar {
    display: none;
  }
  .strip-tab {
    align-items: center;
    border-radius: var(--radius-md) var(--radius-md) 0 0;
    color: var(--text-muted);
    display: flex;
    flex: 0 1 200px;
    height: calc(100% - var(--space-2));
    max-width: 200px;
    min-width: 96px;
    position: relative;
  }
  .strip-tab.pinned {
    flex: none;
    min-width: 0;
  }
  .strip-tab:hover {
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    color: var(--text);
  }
  .strip-tab.current {
    background: var(--surface);
    color: var(--text);
  }
  .strip-tab.dragging {
    opacity: 0.5;
  }
  .strip-tab.drop-before {
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .strip-tab.drop-after {
    box-shadow: inset -2px 0 0 var(--accent);
  }
  .strip-tab-select {
    align-items: center;
    align-self: stretch;
    background: none;
    border: none;
    color: inherit;
    cursor: default;
    display: flex;
    flex: 1 1 auto;
    font: inherit;
    font-size: var(--text-sm);
    gap: var(--space-2);
    min-width: 0;
    padding: 0 var(--space-3);
  }
  .strip-tab-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .strip-tab-close {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    display: inline-flex;
    flex: none;
    margin-right: var(--space-2);
    padding: var(--space-1);
    visibility: hidden;
  }
  .strip-tab:hover .strip-tab-close,
  .strip-tab.current .strip-tab-close {
    visibility: visible;
  }
  .strip-tab-close:hover {
    background: var(--surface2);
    color: var(--text);
  }
  .strip-button {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-sm);
    color: var(--text-muted);
    display: inline-flex;
    flex: none;
    padding: var(--space-2);
  }
  .strip-new {
    align-self: center;
    background: var(--surface2);
    position: sticky;
    right: 0;
  }
  .strip-button:hover,
  .strip-button[data-state='open'] {
    background: var(--surface);
    color: var(--text);
  }
  .strip-all-menu {
    gap: 0;
    max-height: 60vh;
    max-width: 360px;
    min-width: 240px;
    overflow-y: auto;
    padding: var(--space-2);
    position: static;
    z-index: 200;
  }
  .strip-all-filter {
    background: var(--surface2);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    color: var(--text);
    font: inherit;
    font-size: var(--text-sm);
    margin-bottom: var(--space-2);
    padding: var(--space-2) var(--space-3);
  }
  .strip-all-tab {
    align-items: center;
    border-radius: var(--radius-md);
    cursor: default;
    display: flex;
    font-size: var(--text-sm);
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
  }
  .strip-all-tab[data-highlighted] {
    background: var(--surface2);
  }
  .strip-all-tab.current {
    font-weight: 600;
  }
  .strip-all-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .strip-all-none {
    color: var(--text-muted);
    font-size: var(--text-sm);
    padding: var(--space-2) var(--space-3);
  }
</style>
