<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { navigate } from '../../navigation';
  import type { SwitcherEntry } from '../../project-switcher';
  import { tabActions, wantsNewTab } from '../../tab-actions';
  import Icon from '../../ui/Icon.svelte';
  import { pageSwitcher, switcherPlacement } from './switcher.svelte';

  let { docked = false }: { docked?: boolean } = $props();

  const tabs = tabActions();

  const place = $derived(switcherPlacement.place);
  const entries = $derived((place.dock === 'bar') === docked ? pageSwitcher() : null);

  const DRAG_START_PX = 4;
  let dragging = $state(false);

  function drag(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const grip = e.currentTarget as HTMLElement;
    const bar = grip.parentElement?.getBoundingClientRect();
    const half = (bar?.width ?? 0) / 2;
    const fromCenter = (bar ? bar.left + half : e.clientX) - e.clientX;
    grip.setPointerCapture?.(e.pointerId);
    const move = (m: PointerEvent) => {
      if (!dragging && Math.abs(m.clientX - e.clientX) < DRAG_START_PX) return;
      dragging = true;
      const width = window.innerWidth;
      const center = Math.min(Math.max(m.clientX + fromCenter, half), width - half);
      switcherPlacement.set({ dock: 'bottom', x: center / width });
    };
    const stop = () => {
      dragging = false;
      grip.removeEventListener('pointermove', move);
      grip.removeEventListener('pointerup', stop);
      grip.removeEventListener('pointercancel', stop);
    };
    grip.addEventListener('pointermove', move);
    grip.addEventListener('pointerup', stop);
    grip.addEventListener('pointercancel', stop);
  }

  function go(e: MouseEvent, address: string) {
    e.preventDefault();
    if (wantsNewTab(e)) tabs.open(address);
    else navigate(address);
  }
</script>

{#snippet entry(item: SwitcherEntry)}
  <span class="switcher-number">{item.number}</span>
  <span class="switcher-name">{item.label}</span>
  {#if item.needs.length}<span
      class="switcher-count"
      aria-label="{item.needs.length} waiting for you"
      title={['Waiting for you:', ...item.needs].join('\n')}>{item.needs.length}</span
    >{/if}
{/snippet}

<!-- The zoom shell's project switcher (ATM-1413, docs/zoom-shell-design.md §5): over the page's bottom, every project
     of the workspace a click away, the view kept -->
{#if entries}
  <nav
    class="project-switcher"
    class:docked
    class:dragging
    id="project-switcher"
    aria-label="Projects"
    ondragstart={(e) => e.preventDefault()}
    style:left={place.dock === 'bottom' ? `${place.x * 100}%` : null}
  >
    {#if !docked}
      <span
        class="switcher-grip"
        id="project-switcher-grip"
        role="separator"
        aria-orientation="vertical"
        title="Drag along the bottom"
        onpointerdown={drag}><Icon name="grip-vertical" size={14} /></span
      >
    {/if}
    {#each entries.bar as item (item.number)}
      <a
        class="switcher-entry"
        class:current={item.current}
        data-number={item.number}
        href={item.address}
        aria-current={item.current ? 'page' : undefined}
        onclick={(e) => go(e, item.address)}
        onauxclick={(e) => e.button === 1 && go(e, item.address)}>{@render entry(item)}</a
      >
    {/each}
    {#if entries.more.length}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger>
          {#snippet child({ props })}
            <button
              {...props}
              class="switcher-entry switcher-more"
              id="project-switcher-more"
              title="{entries.more.length} more projects"
              class:current={entries.more.some((m) => m.current)}>…</button
            >
          {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.ContentStatic preventScroll={false} aria-label="More projects">
          {#snippet child({ props })}
            <div {...props} class="menu switcher-menu" id="project-switcher-menu">
              {#each entries.more as item (item.number)}
                <DropdownMenu.Item onSelect={() => navigate(item.address)}>
                  {#snippet child({ props: row })}
                    <a
                      {...row}
                      class="switcher-entry switcher-row"
                      class:current={item.current}
                      data-number={item.number}
                      href={item.address}
                      onclick={(e) => go(e, item.address)}
                      onauxclick={(e) => e.button === 1 && go(e, item.address)}>{@render entry(item)}</a
                    >
                  {/snippet}
                </DropdownMenu.Item>
              {/each}
            </div>
          {/snippet}
        </DropdownMenu.ContentStatic>
      </DropdownMenu.Root>
    {/if}
    <button
      class="switcher-dock"
      id="project-switcher-dock"
      title={docked ? 'Back over the page’s bottom' : 'Dock in the bar above'}
      aria-label={docked ? 'Undock the project switcher' : 'Dock the project switcher'}
      onclick={() => switcherPlacement.set(docked ? { dock: 'bottom', x: 0.5 } : { dock: 'bar' })}
      ><Icon name={docked ? 'chevron-down' : 'chevron-up'} size={14} /></button
    >
  </nav>
{/if}

<style>
  .project-switcher {
    align-items: center;
    background: var(--surface2);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    bottom: calc(24px + var(--space-6));
    box-shadow: 0 4px 16px color-mix(in srgb, var(--overlay) 40%, transparent);
    display: flex;
    gap: var(--space-1);
    left: 50%;
    max-width: calc(100vw - 2 * var(--space-9));
    padding: var(--space-2);
    position: fixed;
    translate: -50% 0;
    z-index: 60;
  }
  .project-switcher.docked {
    background: none;
    border: none;
    bottom: auto;
    box-shadow: none;
    flex: none;
    left: auto;
    margin-left: var(--space-3);
    max-width: 60%;
    padding: 0;
    position: relative;
    translate: none;
    z-index: auto;
  }
  .docked .switcher-entry {
    padding: var(--space-1) var(--space-3);
  }
  .docked .switcher-menu {
    bottom: auto;
    top: calc(100% + var(--space-2));
  }
  .switcher-grip {
    color: var(--text-muted);
    cursor: grab;
    display: inline-flex;
    flex: none;
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
  }
  .project-switcher.dragging,
  .project-switcher.dragging * {
    cursor: grabbing;
    user-select: none;
    -webkit-user-select: none;
  }
  .switcher-dock {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-pill);
    color: var(--text-muted);
    cursor: pointer;
    display: inline-flex;
    flex: none;
    padding: var(--space-1);
  }
  .switcher-dock:hover {
    background: var(--surface);
    color: var(--text);
  }
  .switcher-entry {
    align-items: center;
    background: none;
    border: none;
    border-radius: var(--radius-pill);
    color: var(--text-muted);
    display: flex;
    font: inherit;
    font-size: var(--text-sm);
    gap: var(--space-2);
    min-width: 0;
    padding: var(--space-2) var(--space-4);
    text-decoration: none;
    white-space: nowrap;
  }
  .switcher-entry:hover {
    background: var(--surface);
    color: var(--text);
  }
  .switcher-entry.current {
    background: var(--surface);
    color: var(--text);
    font-weight: 600;
  }
  .switcher-name {
    max-width: 16ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .switcher-number {
    color: var(--text-muted);
    font-size: var(--text-2xs);
    font-variant-numeric: tabular-nums;
  }
  .switcher-count {
    background: var(--accent);
    border-radius: var(--radius-pill);
    color: var(--on-accent);
    font-size: var(--text-2xs);
    font-weight: 600;
    padding: 0 var(--space-2);
  }
  .switcher-menu {
    bottom: calc(100% + var(--space-3));
    gap: var(--space-1);
    padding: var(--space-2);
    right: 0;
    top: auto;
  }
  .switcher-row {
    border-radius: var(--radius-md);
  }
</style>
