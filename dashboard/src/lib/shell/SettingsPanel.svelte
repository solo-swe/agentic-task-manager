<script lang="ts">
  import { MODE_LABELS, MODE_PREFS, type ModePref } from '../appearance';
  import { featureOn } from '../customization';
  import { customization } from '../customization.svelte';
  import type { IconName } from '../ui/Icon.svelte';
  import { dashboard } from '../state.svelte';
  import Icon from '../ui/Icon.svelte';

  // The ⋯ menu (T-323; ATM-964, docs/settings-page-design.md §2): the mode switch, then Settings…, Workspaces…, What's
  // new and Help;
  // the rest of the settings are on the Settings page. In the browser, when the tasks were last loaded too
  const MODE_ICONS: Record<ModePref, IconName> = { system: 'monitor', light: 'sun', dark: 'moon' };
  const lastLoaded = $derived(
    new Date(dashboard.loadedAt).toLocaleTimeString(undefined, {
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
    }),
  );
  /** The menu closed, then `action` */
  function then(action: () => void) {
    dashboard.settingsOpen = false;
    action();
  }
</script>

<div class="menu-label">Mode</div>
<div class="mode-switch" role="group" aria-label="Color mode" id="mode-control">
  {#each MODE_PREFS as pref (pref)}
    <button
      class="mode-btn"
      class:active={dashboard.modePref === pref}
      data-mode={pref}
      aria-pressed={dashboard.modePref === pref}
      onclick={() => dashboard.setModePref(pref)}><Icon name={MODE_ICONS[pref]} size={14} /> {MODE_LABELS[pref]}</button
    >
  {/each}
</div>
<hr class="menu-separator" />
<div class="menu-items">
  <button class="menu-item" id="settings-open" onclick={() => then(() => dashboard.openSettings())}
    ><span>Settings…</span><kbd>⌘,</kbd></button
  >
  <!-- The Workspaces screen (ATM-844): where another workspace is chosen, and projects added or removed; with the
       Workspaces feature on (ATM-964) -->
  {#if featureOn(customization.value, 'workspaces')}
    <button class="menu-item" id="workspaces-open" onclick={() => then(() => dashboard.openWorkspaces())}
      >Workspaces…</button
    >
  {/if}
  <!-- "New" while this version's notes are unread (the title bar's version chip had it before, ATM-964) -->
  <button class="menu-item" id="whats-new-open" onclick={() => then(() => dashboard.openWhatsNew())}
    ><span>What’s new</span>{#if dashboard.releaseNotesUnseen}<span class="version-new">new</span>{/if}</button
  >
  <button class="menu-item" id="help-open" onclick={() => then(() => dashboard.openHelp())}>Help</button>
</div>
{#if !dashboard.live}
  <hr class="menu-separator" />
  <div class="menu-note" id="last-loaded">Last loaded {lastLoaded}</div>
{/if}

<style>
  .menu-separator {
    border: none;
    border-top: 1px solid var(--border);
    margin: 0;
  }
  /* Close together, at atm's menu text size (the body sets none) */
  .menu-items {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0 calc(-1 * var(--space-3));
  }
  .menu-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-4);
    width: 100%;
    padding: var(--space-3);
    border: none;
    border-radius: var(--radius-md);
    background: none;
    color: var(--text);
    font: inherit;
    font-size: var(--text-md);
    text-align: left;
    cursor: pointer;
  }
  .menu-item:hover,
  .menu-item:focus-visible {
    background: var(--surface2);
  }
  kbd {
    color: var(--text-muted);
    font-family: inherit;
    font-size: var(--text-xs);
  }
</style>
