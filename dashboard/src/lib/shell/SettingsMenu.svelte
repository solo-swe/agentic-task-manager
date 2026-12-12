<script lang="ts">
  import { Popover } from 'bits-ui';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';
  import SettingsPanel from './SettingsPanel.svelte';

  // The ⋯ button at the title bar's right end (T-323): a small menu under it (SettingsPanel), the same in the browser
  // and the atm app (ATM-964, docs/settings-page-design.md §2)
</script>

<!-- A popover, Bits UI's (T-431): focus moves in and stays while it is open, Escape or a click outside closes it, and
     focus goes back to the button. Placed by CSS under the button -->
<div class="menu-anchor settings">
  <Popover.Root bind:open={dashboard.settingsOpen}>
    <Popover.Trigger>
      {#snippet child({ props })}
        <button
          {...props}
          class="menu-trigger settings-btn"
          id="settings-btn"
          aria-label="Menu"
          title="Mode, settings and help"><Icon name="ellipsis-vertical" /></button
        >
      {/snippet}
    </Popover.Trigger>
    <Popover.ContentStatic role="dialog" aria-label="Menu">
      {#snippet child({ props })}
        <div {...props} class="menu settings-menu" id="settings-menu">
          <SettingsPanel />
        </div>
      {/snippet}
    </Popover.ContentStatic>
  </Popover.Root>
</div>
