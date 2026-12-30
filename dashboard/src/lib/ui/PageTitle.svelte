<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /** The heading's level: 1 on an item's page, 3 in the details panel */
    level?: 1 | 3;
    class?: string;
    /** What names the item for short (a task's key, a review's reference), muted before its name */
    reference?: Snippet;
    children: Snippet;
  }
  let { level = 1, class: extra = '', reference, children }: Props = $props();
</script>

<!-- An item's title, the same everywhere it heads a page (Hakan, CR-644: a task's details are the model): its reference
     muted, in the title's own size and type, then its name -->
<svelte:element this={`h${level}`} class="page-title {extra}">
  {#if reference}<span class="page-title-ref">{@render reference()}</span>{/if}
  <span class="page-title-name">{@render children()}</span>
</svelte:element>

<style>
  .page-title {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
    min-width: 0;
    margin: 0;
    font-size: var(--text-2xl);
    font-weight: 600;
    line-height: 1.3;
    letter-spacing: -0.01em;
  }
  .page-title-ref {
    flex: none;
    color: var(--text-muted);
    white-space: nowrap;
  }
  .page-title-name {
    min-width: 0;
  }
</style>
