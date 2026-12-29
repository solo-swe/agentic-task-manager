<script lang="ts">
  import type { HTMLAttributes } from 'svelte/elements';

  let { color, name, ...rest }: { color: string; name: string } & HTMLAttributes<HTMLSpanElement> = $props();
</script>

<span class="chip-swatch" role="img" aria-label={name} title={name} style:background={color} {...rest}></span>

<style>
  /* ATM-1144: from app.css */
  .chip-swatch {
    display: inline-block;
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: var(--radius-round);
    align-self: center;
  }
</style>
