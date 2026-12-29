import { addressParams, itemOf, reviewOf } from './address';
import { ALL_PROJECTS_ROW, isRow, type AppTab } from './app-tabs.svelte';
import type { ProjectEntry } from './load';
import { getPref, setPref } from './prefs';
import { chosenCount, type NeedsYouChoice } from './needs-you-choice';
import { inboxBadge, inboxQuestions, reviewsWaiting } from './projects';
import { groupedOrder, type TabLayout, type TabLayouts } from './sidebar-look';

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
 * whichever of its tabs it shows: the tasks and reviews Settings counts (`choice`, ATM-1094; none while Settings
 * leaves the count off the rows: null), and the inbox's questions asked of you, with the Inbox on (`inbox`, ATM-964);
 * All Projects', every project's. None for a project the workspace no longer lists */
export function rowBadge(
  home: string,
  projects: readonly ProjectEntry[],
  inbox: boolean,
  choice: NeedsYouChoice | null,
): number {
  const count = (p: ProjectEntry) =>
    p.missing ? 0 : (choice ? chosenCount(p, choice) : 0) + (inbox ? inboxQuestions(p) : 0);
  if (home === ALL_PROJECTS_ROW) return projects.reduce((n, p) => n + count(p), 0);
  const project = projects.find((p) => p.id === home);
  return project ? count(project) : 0;
}

/** The sidebar's sections: the Projects rows (ATM-904), the pinned tabs, then the open ones, each in the window's
 * order */
export function tabSections(tabs: readonly AppTab[]): TabSections {
  const others = tabs.filter((t) => !isRow(t));
  return { rows: tabs.filter(isRow), pinned: others.filter((t) => t.pinned), open: others.filter((t) => !t.pinned) };
}

export interface TabSections {
  rows: AppTab[];
  pinned: AppTab[];
  open: AppTab[];
}

/** The sidebar's sections as it shows them: Pinned and Open each grouped by project where its layout says
 * (ATM-1151) */
export function shownSections(
  tabs: readonly AppTab[],
  layouts: TabLayouts,
  projectOf: (tab: AppTab) => string | null,
): TabSections {
  const { rows, pinned, open } = tabSections(tabs);
  const laid = (list: AppTab[], layout: TabLayout) => (layout === 'grouped' ? groupedOrder(list, projectOf) : list);
  return { rows, pinned: laid(pinned, layouts.pinned), open: laid(open, layouts.open) };
}

/** The tab ⌘1 to ⌘9 (Ctrl elsewhere) select, `n` from 1 (ATM-1319, docs/keyboard-shortcuts-design.md §3.1): the
 * sidebar's `n`th entry, the rows first, then Pinned, then Open; 9 the last whatever its place, as a browser's ⌘9.
 * None past the last */
export function numberedEntry(sections: TabSections, n: number): AppTab | undefined {
  const entries = [...sections.rows, ...sections.pinned, ...sections.open];
  return n === 9 ? entries.at(-1) : entries[n - 1];
}

/** Each numbered entry's number, by its tab's ID: the first eight's own, 9 on the last past them */
export function entryNumbers(sections: TabSections): Map<string, number> {
  const entries = [...sections.rows, ...sections.pinned, ...sections.open];
  const numbers = new Map(entries.slice(0, 8).map((tab, at) => [tab.id, at + 1]));
  const last = entries.at(-1);
  if (last && entries.length > 8) numbers.set(last.id, 9);
  return numbers;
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
