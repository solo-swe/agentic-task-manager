// Frozen tabs (ATM-890): a tab frozen stays as it is; a link followed in it opens in a new tab, shown at once. What
// counts as leaving the tab: going to another place (another workspace, another project, All projects or another
// page of the app's own, New Tab, the Workspaces screen) or to an item's own page (a task, a document, a review). What
// stays in the tab, its own controls: another of its project's pages (Board, List, Dependencies, the Inbox, Code
// Reviews, …), its filters, search and options (the query), and what opens over its page (a task's details, the
// document viewer).
import { addressParams } from './address';

/** Where an address is: its workspace and its scope (a project, All projects, New Tab, the Workspaces screen) */
function scopeOf(params: URLSearchParams): string {
  const workspace = params.get('workspace') ?? '';
  const project = params.get('project');
  const scope = project
    ? `project:${project}`
    : params.has('overview')
      ? 'all'
      : params.has('new')
        ? 'new'
        : params.has('workspaces')
          ? 'workspaces'
          : 'other';
  return `${workspace}|${scope}`;
}

/** The item's own page an address names, if any: a task's, a document's, a review's (its sub-tabs are its one page) */
function itemOf(params: URLSearchParams): string | null {
  for (const key of ['taskpage', 'docpage', 'review'] as const) {
    const value = params.get(key);
    if (value !== null) return `${key}:${value}`;
  }
  return null;
}

/** Whether going from `from` to `to` leaves a frozen tab (and so opens in a new tab), rather than changing it in place */
export function leavesFrozen(from: string, to: string): boolean {
  const [a, b] = [addressParams(from), addressParams(to)];
  if (scopeOf(a) !== scopeOf(b)) return true;
  const item = itemOf(b);
  return item !== null && item !== itemOf(a);
}
