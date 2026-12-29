<script lang="ts">
  import type { Snippet } from 'svelte';
  import HintScroll from '../ui/HintScroll.svelte';

  let { children }: { children: Snippet } = $props();
</script>

<HintScroll item=".kanban-card" outer="kanban-scroll" body="kanban-cards">
  {@render children()}
</HintScroll>
