<script lang="ts">
  import { ContextMenu } from 'bits-ui';
  import { placeAddress, placeOf } from '../../address';
  import { appTabs } from '../../app-tabs.svelte';
  import { knownDocumentTitle } from '../../known-documents.svelte';
  import { navigate } from '../../navigation';
  import { dashboard } from '../../state.svelte';
  import { tabActions, wantsNewTab } from '../../tab-actions';
  import Icon from '../../ui/Icon.svelte';

  const tabs = tabActions();

  const itemAddress = (address: string) => {
    const place = placeOf(address);
    return place.level === 'item' ? placeAddress(place) : null;
  };
  const pins = $derived(appTabs.shown.filter((t) => t.pinned && itemAddress(t.address) !== null));
  const here = $derived(itemAddress(dashboard.address));
  const pinnedHere = $derived(here !== null && pins.some((t) => t.address === here));

  function labelOf(address: string): string {
    const place = placeOf(address);
    if (place.level !== 'item') return address;
    const item = place.item;
    if (item.kind === 'task') return item.key;
    if (item.kind === 'review') return item.id;
    return knownDocumentTitle(place.project, item.path) ?? item.path.split('/').at(-1) ?? item.path;
  }

  function projectOf(address: string): string {
    const place = placeOf(address);
    return place.level === 'item' ? (dashboard.nameOf(place.project) ?? place.project) : '';
  }

  function follow(e: MouseEvent, address: string) {
    e.preventDefault();
    if (wantsNewTab(e)) tabs.open(address);
    else navigate(address);
  }
</script>

<!-- The zoom shell's pins (ATM-1416, docs/zoom-shell-design.md §5): the items you come back to, at the bar's right end;
     each a pinned tab kept at its item's page -->
<div class="crumb-pins" id="crumb-pins">
  {#each pins as pin (pin.id)}
    <ContextMenu.Root>
      <ContextMenu.Trigger>
        {#snippet child({ props })}
          <a
            {...props}
            class="crumb-pin"
            class:current={pin.address === here}
            data-address={pin.address}
            href={pin.address}
            title="{projectOf(pin.address)} · {labelOf(pin.address)}"
            aria-current={pin.address === here ? 'page' : undefined}
            onclick={(e) => follow(e, pin.address)}
            onauxclick={(e) => e.button === 1 && follow(e, pin.address)}
            ><Icon name="pin" size={12} /><span class="crumb-pin-label">{labelOf(pin.address)}</span></a
          >
        {/snippet}
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content preventScroll={false} aria-label="Pin">
          {#snippet child({ props, wrapperProps })}
            <div {...wrapperProps}>
              <div {...props} class="crumb-pin-menu" id="crumb-pin-menu">
                <ContextMenu.Item onSelect={() => appTabs.close(pin.id)}>
                  {#snippet child({ props: item })}
                    <div {...item} class="crumb-pin-menu-item" id="crumb-unpin">
                      <Icon name="pin-off" size={14} />Unpin
                    </div>
                  {/snippet}
                </ContextMenu.Item>
              </div>
            </div>
          {/snippet}
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  {/each}
  {#if here !== null && !pinnedHere}
    <button class="crumb-pin crumb-pin-add" id="crumb-pin-add" title="Pin this page" onclick={() => appTabs.pin(here!)}
      ><Icon name="pin" size={12} />Pin</button
    >
  {/if}
</div>

<style>
  .crumb-pins {
    align-items: center;
    display: flex;
    flex: 0 1 auto;
    gap: var(--space-2);
    margin-left: auto;
    min-width: 0;
    overflow: hidden;
  }
  .crumb-pin {
    align-items: center;
    background: none;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    color: var(--text-muted);
    display: inline-flex;
    flex: 0 1 auto;
    font: inherit;
    font-size: var(--text-xs);
    gap: var(--space-2);
    min-width: 0;
    padding: 0 var(--space-4);
    text-decoration: none;
    white-space: nowrap;
  }
  .crumb-pin:hover,
  .crumb-pin.current {
    background: var(--surface);
    color: var(--text);
  }
  .crumb-pin-label {
    max-width: 20ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .crumb-pin-add {
    border-style: dashed;
    cursor: pointer;
  }
  .crumb-pin-menu {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: 0 8px 24px color-mix(in srgb, var(--overlay) 60%, transparent);
    min-width: 160px;
    padding: var(--space-2);
    z-index: 70;
  }
  .crumb-pin-menu-item {
    align-items: center;
    border-radius: var(--radius-sm);
    color: var(--text);
    cursor: default;
    display: flex;
    font-size: var(--text-sm);
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
  }
  .crumb-pin-menu-item[data-highlighted] {
    background: var(--surface2);
  }
</style>
