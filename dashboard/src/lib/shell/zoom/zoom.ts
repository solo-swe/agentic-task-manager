import { tick } from 'svelte';
import { navigate } from '../../navigation';

/** Which way a step between the zoom shell's levels goes (ATM-1421): down into what was clicked, or up out of it */
export type ZoomDirection = 'in' | 'out';

type TransitionDocument = Document & {
  startViewTransition?: (update: () => Promise<void>) => { finished: Promise<void> };
};

/** Go to `address` a level down or up, the page zooming from `origin` (the tile, card or crumb clicked; the window's
 * middle without one) where the webview has view transitions and motion isn't reduced; at once otherwise */
export function zoomTo(address: string, direction: ZoomDirection, origin: Element | null = null): void {
  const doc = document as TransitionDocument;
  if (!doc.startViewTransition || globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
    navigate(address);
    return;
  }
  const root = doc.documentElement;
  const box = origin?.getBoundingClientRect();
  root.style.setProperty('--zoom-x', box ? `${box.left + box.width / 2}px` : '50%');
  root.style.setProperty('--zoom-y', box ? `${box.top + box.height / 2}px` : '50%');
  root.dataset.zoom = direction;
  doc
    .startViewTransition(() => {
      navigate(address);
      return tick();
    })
    .finished.finally(() => delete root.dataset.zoom);
}
