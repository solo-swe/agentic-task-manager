<script lang="ts">
  import Dialog from '../ui/Dialog.svelte';
  import { pageKeys } from './keys';

  // The review page's keys, listed (ATM-1142, docs/review-page-design.md §11): `?` opens it; none is taken while typing
  // in a box
  let { open, mac, onclose }: { open: boolean; mac: boolean; onclose: () => void } = $props();

  const rows = $derived(pageKeys(mac));
</script>

<Dialog id="review-keys" title="Keys" {open} {onclose}>
  <table class="review-keys">
    <tbody>
      {#each rows as row (row.does)}
        <tr>
          <td class="review-keys-keys">
            {#each row.keys as key, i (key)}{#if i > 0}&nbsp;{/if}<kbd>{key}</kbd>{/each}
          </td>
          <td>{row.does}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p class="review-keys-note">A key is never taken while you type in a box.</p>
</Dialog>

<style>
  .review-keys {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--text-sm);
  }
  .review-keys td {
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }
  .review-keys-keys {
    white-space: nowrap;
    width: 1%;
  }
  .review-keys kbd {
    display: inline-block;
    padding: 0 var(--space-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface2);
    font-family: inherit;
  }
  .review-keys-note {
    margin-top: var(--space-6);
    color: var(--text-muted);
    font-size: var(--text-sm);
  }
</style>
