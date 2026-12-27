<script lang="ts">
  import { linkPath } from './thread-link';

  let {
    root,
    chain,
  }: {
    root: HTMLElement | null;
    chain: string | null;
  } = $props();

  let path = $state<string | null>(null);

  function measure() {
    const id = chain;
    const diffs = root?.querySelector<HTMLElement>('.review-diffs');
    const threads = root?.querySelector<HTMLElement>('#review-threads:not([hidden])');
    if (!root || !id || !diffs || !threads) return (path = null);
    const escaped = CSS.escape(id);
    const mark = diffs.querySelector<HTMLElement>(`.thread-mark[data-chain="${escaped}"]`);
    const thread = threads.querySelector<HTMLElement>(`.chain[data-chain="${escaped}"]`);
    if (!mark || !thread) return (path = null);
    path = linkPath({
      mark: mark.getBoundingClientRect(),
      thread: thread.getBoundingClientRect(),
      diffs: diffs.getBoundingClientRect(),
      threads: threads.getBoundingClientRect(),
      origin: root.getBoundingClientRect(),
    });
  }

  $effect(() => {
    const el = root;
    void chain;
    if (!el) return;
    let frame = 0;
    const later = () => {
      if (!frame)
        frame = requestAnimationFrame(() => {
          frame = 0;
          measure();
        });
    };
    later();
    el.addEventListener('scroll', later, { capture: true, passive: true });
    window.addEventListener('resize', later);
    const resized = new ResizeObserver(later);
    resized.observe(el);
    const changed = new MutationObserver(later);
    changed.observe(el, { childList: true, subtree: true, attributes: true, attributeFilter: ['hidden', 'class'] });
    return () => {
      cancelAnimationFrame(frame);
      el.removeEventListener('scroll', later, { capture: true });
      window.removeEventListener('resize', later);
      resized.disconnect();
      changed.disconnect();
    };
  });
</script>

{#if path}
  <svg class="thread-link" aria-hidden="true" data-chain={chain}>
    <path d={path} />
  </svg>
{/if}

<style>
  .thread-link {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
    z-index: 5;
  }
  .thread-link path {
    fill: none;
    stroke: var(--yellow);
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-dasharray: 4 3;
  }
</style>
