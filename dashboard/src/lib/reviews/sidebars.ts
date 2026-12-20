// The sidebars a review's page has closed (ATM-1139), kept per review for the session, as the file tree's folds are:
// a review opened again in this tab shows them as it was left; another review, both open.
import type { Sidebar } from './keys';

const SIDEBARS_KEY = 'atm-review-sidebars:';
const SIDEBARS: readonly Sidebar[] = ['files', 'threads'];

/** The sidebars closed on review `reviewId`'s page: none if none were kept, or what was kept isn't ours */
export function closedSidebars(reviewId: string): ReadonlySet<Sidebar> {
  let kept: unknown = null;
  try {
    kept = JSON.parse(sessionStorage.getItem(SIDEBARS_KEY + reviewId) ?? 'null');
  } catch {
    // no storage (a private window), or not JSON: both open
  }
  return new Set(Array.isArray(kept) ? SIDEBARS.filter((s) => kept.includes(s)) : []);
}

/** Keep `closed` as review `reviewId`'s closed sidebars; without storage, the page alone keeps them */
export function keepClosedSidebars(reviewId: string, closed: ReadonlySet<Sidebar>) {
  try {
    sessionStorage.setItem(SIDEBARS_KEY + reviewId, JSON.stringify([...closed]));
  } catch {
    // kept for the page only
  }
}
