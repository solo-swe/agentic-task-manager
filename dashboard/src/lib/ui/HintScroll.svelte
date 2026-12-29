<script lang="ts">
  import type { Snippet } from 'svelte';
  import { cutOff, scrollBehavior } from '../scroll';

  let {
    children,
    item,
    outer = '',
    body = '',
    id,
    tag = 'div',
    tabbable = true,
    onscrolled,
  }: {
    children: Snippet;
    item: string;
    outer?: string;
    body?: string;
    id?: string;
    tag?: 'div' | 'span';
    tabbable?: boolean;
    onscrolled?: (scrollTop: number) => void;
  } = $props();
  let el = $state<HTMLElement>();
  let above = $state(0);
  let below = $state(0);

  function update() {
    if (!el) return;
    ({ above, below } = cutOff(el.scrollTop, el.clientHeight, el.querySelectorAll<HTMLElement>(item)));
  }
  $effect(() => {
    if (!el) return;
    update();
    const resize = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(update);
    resize?.observe(el);
    const mutation = new MutationObserver(update);
    mutation.observe(el, { childList: true, subtree: true });
    return () => {
      resize?.disconnect();
      mutation.disconnect();
    };
  });
  const page = (direction: 1 | -1) =>
    el?.scrollBy({ top: direction * el.clientHeight * 0.85, behavior: scrollBehavior() });
</script>

<svelte:element this={tag} class="hint-scroll {outer}">
  {#if above}
    <button
      class="kanban-more top"
      aria-label="Scroll up: {above} more"
      tabindex={tabbable ? undefined : -1}
      onclick={() => page(-1)}>▲ {above} more</button
    >
  {/if}
  <svelte:element
    this={tag}
    class="hint-scroll-body {body}"
    {id}
    bind:this={el}
    onscroll={() => {
      update();
      if (el) onscrolled?.(el.scrollTop);
    }}
  >
    {@render children()}
  </svelte:element>
  {#if below}
    <button
      class="kanban-more bottom"
      aria-label="Scroll down: {below} more"
      tabindex={tabbable ? undefined : -1}
      onclick={() => page(1)}>▼ {below} more</button
    >
  {/if}
</svelte:element>
