<script lang="ts">
  // A card's chip shown as color (ATM-905, docs/ui-simplification-design.md §5.2): a swatch, its name in its tooltip
  // and for screen readers. The rest of its attributes are the chip's own (`data-priority`, `data-label`, …)
  import type { HTMLAttributes } from 'svelte/elements';

  let { color, name, ...rest }: { color: string; name: string } & HTMLAttributes<HTMLSpanElement> = $props();
</script>

<span class="chip-swatch" role="img" aria-label={name} title={name} style:background={color} {...rest}></span>
