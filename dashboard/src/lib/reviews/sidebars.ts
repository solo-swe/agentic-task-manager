import type { Sidebar } from './keys';

const SIDEBARS_KEY = 'atm-review-sidebars:';
const SIDEBARS: readonly Sidebar[] = ['files', 'threads'];

/** The sidebars closed on review `reviewId`'s page: none if none were kept, or what was kept isn't ours */
export function closedSidebars(reviewId: string): ReadonlySet<Sidebar> {
  let kept: unknown = null;
  try {
    kept = JSON.parse(sessionStorage.getItem(SIDEBARS_KEY + reviewId) ?? 'null');
  } catch {}
  return new Set(Array.isArray(kept) ? SIDEBARS.filter((s) => kept.includes(s)) : []);
}

/** Keep `closed` as review `reviewId`'s closed sidebars; without storage, the page alone keeps them */
export function keepClosedSidebars(reviewId: string, closed: ReadonlySet<Sidebar>) {
  try {
    sessionStorage.setItem(SIDEBARS_KEY + reviewId, JSON.stringify([...closed]));
  } catch {}
}
