import type { GroupPages } from './list-source.svelte';

export function loadMore(node: HTMLElement, pages: GroupPages) {
  if (typeof IntersectionObserver === 'undefined') return;
  let current = pages;
  const seen = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting)) void current.next();
  });
  seen.observe(node);
  return {
    update(next: GroupPages) {
      current = next;
    },
    destroy() {
      seen.disconnect();
    },
  };
}

/** Run `shown` once `node` scrolls into view (a swimlane asks for its columns then, ATM-1236); at once where the
 * browser can't tell */
export function onScreen(node: HTMLElement, shown: () => void) {
  if (typeof IntersectionObserver === 'undefined') {
    shown();
    return;
  }
  let run = shown;
  const seen = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting)) {
      run();
      seen.disconnect();
    }
  });
  seen.observe(node);
  return {
    update(next: () => void) {
      run = next;
    },
    destroy() {
      seen.disconnect();
    },
  };
}
