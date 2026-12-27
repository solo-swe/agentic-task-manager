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

/** The element `node` scrolls in: its nearest ancestor that scrolls vertically, none for the page itself */
export function scrollParent(node: HTMLElement): HTMLElement | null {
  for (let at = node.parentElement; at; at = at.parentElement) {
    if (/(auto|scroll)/.test(getComputedStyle(at).overflowY)) return at;
  }
  return null;
}

/** Whether an entry of an observer whose root reaches a screen above and below its view (`rootMargin: '100% 0px'`)
 * is in the view itself */
export function inView({ boundingClientRect: box, rootBounds }: IntersectionObserverEntry): boolean {
  if (!rootBounds) return true;
  const screen = rootBounds.height / 3;
  return box.bottom > rootBounds.top + screen && box.top < rootBounds.bottom - screen;
}

/** An action watching many nodes with one observer, each by its key: `shown` gets the keys of those that came within
 * a screen of the view of the element they scroll in, each once: those in the view together at once (the List's
 * groups then ask for their first pages in one request), those only near it a frame later, in a request of their
 * own; every key at once where the browser can't tell */
export function onScreenTogether(shown: (keys: string[]) => void) {
  const keyOf = new Map<Element, string>();
  let seen: IntersectionObserver | null = null;
  const observer = (node: HTMLElement) =>
    (seen ??= new IntersectionObserver(
      (entries) => {
        const now: string[] = [];
        const next: string[] = [];
        for (const entry of entries) {
          const key = keyOf.get(entry.target);
          if (!entry.isIntersecting || key === undefined) continue;
          seen?.unobserve(entry.target);
          (inView(entry) ? now : next).push(key);
        }
        if (now.length) shown(now);
        if (next.length) requestAnimationFrame(() => shown(next));
      },
      { root: scrollParent(node), rootMargin: '100% 0px' },
    ));
  return (node: HTMLElement, key: string) => {
    if (typeof IntersectionObserver === 'undefined') {
      shown([key]);
      return;
    }
    const seen = observer(node);
    keyOf.set(node, key);
    seen.observe(node);
    return {
      update(next: string) {
        if (next === keyOf.get(node)) return;
        keyOf.set(node, next);
        seen.unobserve(node);
        seen.observe(node);
      },
      destroy() {
        seen.unobserve(node);
        keyOf.delete(node);
      },
    };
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
