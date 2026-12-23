<script lang="ts">
  // Settings ▸ General ▸ Quick add (ATM-1173): the atm app's system-wide shortcut that opens the quick add from any
  // app. Change records the next shortcut pressed (Esc stops); Default sets Ctrl+Alt+Space again. The app registers it
  // and keeps it (api/quick-add-shortcut.ts); in the browser only `q` opens it, on the dashboard's pages
  import { onMount } from 'svelte';
  import { inApp } from '../api/http';
  import { quickAddShortcut, setQuickAddShortcut } from '../api/quick-add-shortcut';
  import { appShell } from '../api/shell';
  import { shortcutLabel, shortcutOf } from '../quick-add';

  /** The app's default (`quick_add::default_shortcut`) */
  const DEFAULT_SHORTCUT = 'Control+Alt+Space';

  let shortcut = $state<string | null>(null);
  let mac = $state(false);
  let recording = $state(false);
  let problem = $state<string | null>(null);

  onMount(() => {
    if (!inApp) return;
    void quickAddShortcut().then((s) => (shortcut = s));
    // macOS's is the system menu bar's window
    void appShell().then((shell) => (mac = shell.system_menu_bar));
  });

  async function set(next: string) {
    recording = false;
    const result = await setQuickAddShortcut(next);
    if (result.ok) {
      shortcut = result.shortcut;
      problem = null;
    } else {
      problem = result.message;
    }
  }

  function onrecordkey(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) {
      recording = false;
      return;
    }
    const next = shortcutOf(e);
    if (next) void set(next);
  }
</script>

<h2 class="settings-label" id="settings-quick-add-title">Quick add</h2>
<div class="quick-add-settings" id="settings-quick-add">
  {#if inApp}
    <p class="settings-note">
      Press this shortcut in any app to add a note to a project’s inbox. On the dashboard’s pages, q does it too.
    </p>
    <div class="settings-row">
      <button
        class="shortcut-field"
        class:recording
        id="quick-add-shortcut"
        aria-label="The quick add’s shortcut: press to change it"
        onclick={() => {
          recording = !recording;
          problem = null;
        }}
        onkeydown={onrecordkey}
        onblur={() => (recording = false)}
      >
        {#if recording}Press the new shortcut…{:else if shortcut}<kbd>{shortcutLabel(shortcut, mac)}</kbd>{:else}…{/if}
      </button>
      <button
        class="mode-btn"
        id="quick-add-shortcut-default"
        disabled={shortcut === null || shortcutLabel(shortcut, mac) === shortcutLabel(DEFAULT_SHORTCUT, mac)}
        onclick={() => void set(DEFAULT_SHORTCUT)}>Default</button
      >
    </div>
    {#if recording}
      <p class="settings-note">Hold one or more of Ctrl, Alt, Shift{mac ? ', ⌘' : ''} and press a key. Esc stops.</p>
    {/if}
    {#if problem}<p class="settings-note quick-add-shortcut-problem" role="alert" id="quick-add-shortcut-problem">
        {problem}
      </p>{/if}
  {:else}
    <p class="settings-note" id="quick-add-browser">
      Press q on any page to add a note to a project’s inbox. The atm app can also open it from any app, with a shortcut
      you choose.
    </p>
  {/if}
</div>

<style>
  .quick-add-settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .shortcut-field {
    min-width: 12em;
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .shortcut-field.recording {
    border-color: var(--accent);
    color: var(--text-muted);
  }
  .quick-add-shortcut-problem {
    color: var(--red);
  }
</style>
