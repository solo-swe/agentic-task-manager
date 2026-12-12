// A tab's row in the tab-focused sidebar (ATM-807, docs/tab-focused-layout-design.md §5.1): what its badge counts, and
// which tabs each section holds. Its title and icon are the strip's (places.ts `tabTitle`).
import { addressParams, itemOf, reviewOf } from './address';
import { ALL_PROJECTS_ROW, isRow, type AppTab } from './app-tabs.svelte';
import type { ProjectEntry } from './load';
import { getPref, setPref } from './prefs';
import { inboxBadge, inboxQuestions, needsYou, reviewsWaiting } from './projects';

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

/** The badge on a Projects row (ATM-904, docs/ui-simplification-design.md §3.1): what waits on you in its project,
 * whichever of its tabs it shows: the tasks and reviews its *N need you* counts, and the inbox's questions asked of
 * you, with the Inbox on (`inbox`, ATM-964); All Projects', every project's. None for a project the workspace no
 * longer lists */
export function rowBadge(home: string, projects: readonly ProjectEntry[], inbox: boolean): number {
  const count = (p: ProjectEntry) => (p.missing ? 0 : needsYou(p) + (inbox ? inboxQuestions(p) : 0));
  if (home === ALL_PROJECTS_ROW) return projects.reduce((n, p) => n + count(p), 0);
  const project = projects.find((p) => p.id === home);
  return project ? count(project) : 0;
}

/** The sidebar's sections: the Projects rows (ATM-904), the pinned tabs, then the open ones, each in the window's
 * order */
export function tabSections(tabs: readonly AppTab[]): { rows: AppTab[]; pinned: AppTab[]; open: AppTab[] } {
  const others = tabs.filter((t) => !isRow(t));
  return { rows: tabs.filter(isRow), pinned: others.filter((t) => t.pinned), open: others.filter((t) => !t.pinned) };
}

/** The workspace's Projects rows (ATM-904): its projects there, in its order, then All Projects when it has more than
 * one (CR-279). A project whose folder is gone keeps its row, to remove it from there */
export function rowHomes(projects: readonly ProjectEntry[]): string[] {
  const ids = projects.map((p) => p.id);
  return ids.length > 1 ? [...ids, ALL_PROJECTS_ROW] : ids;
}

/** Where an old `/new` link goes now New Tab is gone (ATM-961, docs/ui-simplification-design.md §3.3): the workspace's
 * first Projects row, its first project; All Projects when it has none */
export function newTabRow(projects: readonly ProjectEntry[]): string {
  return projects[0]?.id ?? ALL_PROJECTS_ROW;
}

/** The workspaces whose tabs have become their rows; a malformed list reads as none, a malformed entry as absent */
function upgradedWorkspaces(): string[] {
  const kept: unknown = getPref('rowsUpgraded', []);
  return Array.isArray(kept) ? kept.filter((w): w is string => typeof w === 'string') : [];
}

/** Whether workspace `workspace`'s tabs from an earlier version have become its Projects rows (ATM-961: once each) */
export function rowsUpgraded(workspace: string): boolean {
  return upgradedWorkspaces().includes(workspace);
}

/** Workspace `workspace`'s tabs have become its rows: not again */
export function markRowsUpgraded(workspace: string): void {
  const done = upgradedWorkspaces();
  if (!done.includes(workspace)) setPref('rowsUpgraded', [...done, workspace]);
}

/** Where a row moved one place up (−1) or down (1) goes among the projects' rows: before the row it then precedes, or
 * last (`null`); none when it can't go further, or for All Projects, which keeps its place */
export function rowStep(homes: readonly string[], home: string, step: -1 | 1): { before: string | null } | null {
  const projects = homes.filter((h) => h !== ALL_PROJECTS_ROW);
  const at = projects.indexOf(home);
  const to = at + step;
  if (at < 0 || to < 0 || to >= projects.length) return null;
  const rest = projects.filter((h) => h !== home);
  return { before: rest[to] ?? null };
}
