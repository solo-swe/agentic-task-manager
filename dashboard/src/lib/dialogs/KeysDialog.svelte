<script lang="ts">
  import Dialog from '../ui/Dialog.svelte';
  import { appKeys } from '../app-keys';
  import { dashboard } from '../state.svelte';
  import { menuDefinition, type MenuDef } from '../api/menu';
  import type { KeyRow } from '../reviews/keys';
  import type { Keymap } from '../shortcuts';

  let {
    open,
    keymap,
    inApp,
    pageRows,
    pageName,
    onclose,
  }: {
    open: boolean;
    keymap: Keymap;
    inApp: boolean;
    pageRows: readonly KeyRow[];
    pageName: string;
    onclose: () => void;
  } = $props();

  let menus = $state<MenuDef[]>([]);
  $effect(() => {
    if (open && inApp) void menuDefinition().then((defs) => (menus = defs));
  });

  const parts = $derived([
    {
      id: 'keys-app',
      name: inApp ? 'In the app' : 'On every page',
      rows: appKeys(menus, keymap, inApp, dashboard.zoomShell),
    },
    ...(pageRows.length ? [{ id: 'keys-page', name: pageName, rows: pageRows }] : []),
  ]);
</script>

<Dialog id="keys" title="Keys" {open} {onclose}>
  {#each parts as part (part.id)}
    <h4 class="keys-part">{part.name}</h4>
    <table class="keys" id={part.id}>
      <tbody>
        {#each part.rows as row (row.does)}
          <tr>
            <td class="keys-keys">
              {#each row.keys as key, i (key)}{#if i > 0}&nbsp;{/if}<kbd>{key}</kbd>{/each}
            </td>
            <td>{row.does}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/each}
  <p class="keys-note">A key is never taken while you type in a box.</p>
</Dialog>

<style>
  .keys-part {
    margin: var(--space-6) 0 var(--space-2);
    color: var(--text-muted);
    font-size: var(--text-sm);
    font-weight: 600;
  }
  .keys-part:first-child {
    margin-top: 0;
  }
  .keys {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .keys td {
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }
  .keys-keys {
    white-space: nowrap;
    width: 1%;
  }
  .keys kbd {
    display: inline-block;
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface2);
    font-family: inherit;
  }
  .keys-note {
    margin-top: var(--space-6);
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
</style>
