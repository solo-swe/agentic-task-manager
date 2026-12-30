<script lang="ts">
  import type { KeyCombo } from '$generated/api';
  import { inApp } from '../api/http';
  import { shortcutLabel } from '../api/menu';
  import { customization } from '../customization.svelte';
  import { heldHints } from '../held-hints.svelte';
  import {
    browserTakes,
    keyRows,
    recordedKey,
    refusalOf,
    withDefaultKeys,
    withKey,
    withKeyMoved,
    type KeyRefusal,
    type KeyRowSetting,
  } from '../key-settings';
  import { keymap } from '../keymap.svelte';
  import { firstNumber, heldLabel, keyLabel, type ShortcutName } from '../shortcuts';

  const mac = $derived(heldHints.mac);
  const rows = $derived(keyRows(mac));
  const groups = $derived([...new Set(rows.map((r) => r.group))]);
  const changed = $derived(
    new Set(customization.value.keys.filter((k) => k.platform === (mac ? 'mac' : 'others')).map((k) => k.action)),
  );

  let recording = $state<ShortcutName | null>(null);
  let refused = $state<{ action: ShortcutName; combo: KeyCombo; why: KeyRefusal } | null>(null);

  const doesOf = (action: ShortcutName) => rows.find((r) => r.action === action)?.does ?? action;

  function keyShown(row: KeyRowSetting): string | null {
    if (row.scope === 'numbers') {
      const held = heldLabel(keymap.value, row.action);
      return held === null ? null : `${held} ${firstNumber(row.action)}–9`;
    }
    return keyLabel(keymap.value, row.action);
  }

  function reasonOf(why: KeyRefusal): string {
    switch (why.kind) {
      case 'taken':
        return `${doesOf(why.by)} has this key.`;
      case 'system':
        return 'The system takes this key before any app.';
      case 'page':
        return 'The page needs Esc, Enter, Tab and the arrows alone.';
      case 'mnemonic':
        return 'On Windows and Linux, Alt and a letter or digit opens the menus.';
      case 'altgr':
        return 'On Windows and Linux, Ctrl+Alt is AltGr, which types characters.';
    }
  }

  const keep = (keys: typeof customization.value.keys) => void customization.change({ ...customization.value, keys });

  function onrecordkey(e: KeyboardEvent, row: KeyRowSetting) {
    if (recording !== row.action) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) {
      recording = null;
      return;
    }
    const combo = recordedKey(e, mac, row.scope);
    if (!combo) return;
    recording = null;
    const why = refusalOf(combo, row.action, keymap.value);
    if (why) {
      refused = { action: row.action, combo, why };
      return;
    }
    refused = null;
    keep(withKey(customization.value.keys, row.action, combo, mac));
  }

  function moveHere() {
    if (refused?.why.kind !== 'taken') return;
    keep(withKeyMoved(customization.value.keys, refused.action, refused.combo, refused.why.by, mac));
    refused = null;
  }
</script>

<section class="settings-section" id="settings-keys" aria-labelledby="settings-keys-title">
  <h1 class="settings-title" id="settings-keys-title">Keys</h1>
  <p class="settings-note">
    The keys on {mac ? 'a Mac' : 'Windows and Linux'}: click one and press another to change it. Changes made here are
    kept for every {mac ? 'Mac' : 'Windows and Linux machine'} you use atm on.
  </p>
  <div class="settings-row">
    <button
      class="mode-btn"
      id="keys-reset-all"
      disabled={changed.size === 0}
      onclick={() => {
        refused = null;
        keep(withDefaultKeys(customization.value.keys, mac));
      }}>Reset all</button
    >
  </div>
  <table class="key-settings">
    {#each groups as group (group)}
      <tbody>
        <tr class="key-group">
          <th colspan="3" scope="colgroup"><h2 class="settings-label">{group}</h2></th>
        </tr>
        {#each rows.filter((r) => r.group === group) as row (row.action)}
          {@const shown = keyShown(row)}
          {@const combo = keymap.value.keys[row.action]}
          <tr id="key-{row.action}">
            <td class="key-does">{row.does}</td>
            <td class="key-field-cell">
              <button
                class="key-field"
                class:recording={recording === row.action}
                aria-label="{row.does}: {shown ?? 'no key'}. Press to change it"
                onclick={() => {
                  recording = recording === row.action ? null : row.action;
                  refused = null;
                }}
                onkeydown={(e) => onrecordkey(e, row)}
                onblur={() => recording === row.action && (recording = null)}
              >
                {#if recording === row.action}{row.scope === 'numbers'
                    ? 'Hold the modifiers, press a digit…'
                    : 'Press the new key…'}{:else if shown}<kbd>{shown}</kbd>{:else}<span class="key-none">None</span
                  >{/if}
              </button>
              {#if !inApp && combo && browserTakes(combo, row.action, mac)}
                <span class="key-app-only" title="The browser takes this key first">in the app only</span>
              {/if}
            </td>
            <td class="key-actions">
              <button
                class="mode-btn key-clear"
                aria-label="Take {row.does}’s key away"
                title="No key"
                disabled={combo === null}
                onclick={() => {
                  refused = null;
                  keep(withKey(customization.value.keys, row.action, null, mac));
                }}>×</button
              >
              <button
                class="mode-btn key-reset"
                aria-label="Reset {row.does}’s key"
                disabled={!changed.has(row.action)}
                onclick={() => {
                  refused = null;
                  keep(withDefaultKeys(customization.value.keys, mac, row.action));
                }}>Reset</button
              >
            </td>
          </tr>
          {#if refused?.action === row.action}
            <tr class="key-refused-row">
              <td colspan="3">
                <p class="key-refused" role="alert" id="key-refused">
                  <kbd>{shortcutLabel(refused.combo, mac)}</kbd>
                  {reasonOf(refused.why)}
                  {#if refused.why.kind === 'taken'}
                    <button class="mode-btn" id="key-move-here" onclick={moveHere}>Move it here</button>
                  {/if}
                </p>
              </td>
            </tr>
          {/if}
        {/each}
      </tbody>
    {/each}
  </table>
  <p class="settings-note" id="keys-fixed">
    Always, and not to be changed: the arrows move among the cards, tiles and rows, Enter opens the one chosen, Esc
    closes a menu or a dialog, and Tab goes through the page’s controls.
  </p>
</section>

<style>
  .key-settings {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .key-settings td {
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--border);
  }
  .key-group th {
    padding: var(--space-5) 0 var(--space-2);
    text-align: left;
    font-weight: inherit;
  }
  .key-settings tbody:first-of-type .key-group th {
    padding-top: var(--space-2);
  }
  .key-field-cell {
    white-space: nowrap;
  }
  .key-field {
    min-width: 10em;
    padding: var(--space-1) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .key-field.recording {
    border-color: var(--accent);
    color: var(--text-muted);
  }
  .key-none,
  .key-app-only {
    color: var(--text-muted);
  }
  .key-app-only {
    margin-left: var(--space-2);
    font-size: var(--text-xs);
  }
  .key-actions {
    width: 1%;
    white-space: nowrap;
    text-align: right;
  }
  .key-refused {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
    color: var(--red);
  }
</style>
