export const HIGHLIGHT_MS = 2000;

/** How far something scrolls before its title bar compacts: the dashboard's title bar, the scrolling dialogs (Help,
 * What's new) and the document viewer all compact at the same point */
export const COMPACT_AFTER_PX = 8;

/** Whether a title bar over content scrolled this far is compact, `compact` saying whether it is now: it compacts past
 * COMPACT_AFTER_PX, and grows back only at the top. A bar in the content's flow moves the content when it changes
 * size, and the browser's scroll anchoring scrolls to make up for it; with one point for both, a page scrolled just
 * past it went back under it as the bar shrank, and the bar flickered between its sizes. At the top the browser
 * anchors nothing, so it stays put. */
export function compactAt(scrollTop: number, compact: boolean): boolean {
  return compact ? scrollTop > 0 : scrollTop > COMPACT_AFTER_PX;
}

/** How to scroll: smoothly, but at once for someone who asked their system to reduce motion (T-345) */
export function scrollBehavior(): ScrollBehavior {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth';
}

/** What a scroller without a scrollbar needs for its "▲ N more" / "▼ N more" hints */
export interface Box {
  offsetTop: number;
  offsetHeight: number;
}

/**
 * How many items are at least partly out of view above and below a scroller showing `top` to `top + height` (the
 * items' offsetTop is relative to the scroller, which is positioned). A pixel of slack keeps rounding from counting
 * an item that is just in view.
 */
export function cutOff(top: number, height: number, items: Iterable<Box>): { above: number; below: number } {
  const bottom = top + height;
  let above = 0;
  let below = 0;
  for (const item of items) {
    if (item.offsetTop < top - 1) above++;
    else if (item.offsetTop + item.offsetHeight > bottom + 1) below++;
  }
  return { above, below };
}

const READER_INPUT = ['wheel', 'touchstart', 'mousedown', 'keydown'] as const;

/** Keep `el` scrolled to `top` while what it holds is still being drawn, for `ms` at most, until the reader scrolls
 * it themselves: a scroller shown again where it was left, its content arriving after it */
export function holdScrolled(el: HTMLElement, top: number, ms = 3000): void {
  if (top <= 0) return;
  const end = performance.now() + ms;
  let held = true;
  const release = () => (held = false);
  for (const name of READER_INPUT) el.addEventListener(name, release, { passive: true });
  const step = () => {
    if (!held || !el.isConnected || performance.now() > end) {
      for (const name of READER_INPUT) el.removeEventListener(name, release);
      return;
    }
    if (Math.abs(el.scrollTop - top) >= 1) el.scrollTop = top;
    requestAnimationFrame(step);
  };
  step();
}

/** Scroll a task card into view and flash its border, as the legacy "needs:" links did. */
export function scrollToTask(id: string) {
  const el = document.getElementById('task-' + id);
  if (!el) return;
  el.scrollIntoView({ behavior: scrollBehavior(), block: 'center' });
  el.style.borderColor = 'var(--yellow)';
  el.style.boxShadow = '0 0 12px color-mix(in srgb, var(--yellow) 30%, transparent)';
  setTimeout(() => {
    el.style.borderColor = '';
    el.style.boxShadow = '';
  }, HIGHLIGHT_MS);
}
