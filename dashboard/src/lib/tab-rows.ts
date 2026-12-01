// A tab's row in the tab-focused sidebar (ATM-807, docs/tab-focused-layout-design.md §5.1): what its badge counts, and
// which tabs each section holds. Its title and icon are the strip's (places.ts `tabTitle`).
import { addressParams, itemOf, reviewOf } from './address';
import type { AppTab } from './app-tabs.svelte';
import type { ProjectEntry } from './load';
import { inboxBadge, reviewsWaiting } from './projects';

/** The badge on a tab's row, by its page: Inbox, the items waiting there and the questions waiting on you; Code Reviews, the reviews waiting on you (All
 * projects' sums its projects'); a review, 1 while it waits on you; none for any other page */
export function tabBadge(address: string, projects: readonly ProjectEntry[]): number {
  const id = addressParams(address).get('project');
  const project = id === null ? undefined : projects.find((p) => p.id === id);
  const review = reviewOf(address).review;
  if (review) {
    return project?.summary?.needs_you_reviews?.some((r) => r.reference === review) ? 1 : 0;
  }
  const item = itemOf(address);
  if (item === 'inbox') return inboxBadge(project);
  if (item !== 'reviews') return 0;
  return id === null ? projects.reduce((n, p) => n + reviewsWaiting(p), 0) : reviewsWaiting(project);
}

/** The sidebar's two sections: the pinned tabs, then the open ones, each in the window's order */
export function tabSections(tabs: readonly AppTab[]): { pinned: AppTab[]; open: AppTab[] } {
  return { pinned: tabs.filter((t) => t.pinned), open: tabs.filter((t) => !t.pinned) };
}
