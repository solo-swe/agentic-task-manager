<script lang="ts">
  import type { Snippet } from 'svelte';
  import { hostsPageBars, titleBar } from './title-bar.svelte';

  let { children, replacesTitle = false }: { children: Snippet; replacesTitle?: boolean } = $props();

  const hosted = $derived(hostsPageBars());
</script>

{#if hosted}
  <!-- Svelte removes a page's nodes from its first to its last: those stay here (hidden), the moved element between
       them, so a removal never walks from where it was moved to; it is removed on its own (title-bar.svelte.ts) -->
  <span class="title-bar-anchor" hidden></span>
  <div
    class="title-bar-part"
    class:replaces-title={replacesTitle}
    {@attach (element) => titleBar.add(element, replacesTitle)}
  >
    {@render children()}
  </div>
  <span class="title-bar-anchor" hidden></span>
{:else}
  {@render children()}
{/if}
