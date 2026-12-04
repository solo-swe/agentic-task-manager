// Frozen tabs (ATM-890): a tab frozen stays as it is; a link followed in it opens in a new tab, shown at once.
// Tab-focused only (ATM-892). A frozen tab is its page: its scope (its workspace and project, All projects, New Tab,
// the Workspaces screen), its item (the sidebar's: Overview, Inbox, Tasks, Timeline, Code Reviews, Documents,
// Analysis; docs/sidebar-overhaul-design.md) and the item's own page if it shows one (a task's, a document's, a
// review's). A step that changes any of the three leaves it (CR-269: the Progress tab from a board, the Inbox, a
// sprint's board from the Timeline); what stays is the page's own controls: its views (Board, List, Dependencies;
// Progress, Agents; a review's sub-tabs), its filters, search and options (the query), and what opens over it (a
// task's details, the document viewer). A step that is a link whatever its address (the Progress popup's, which
// change the filters: they aren't in the address) says so itself: `navigate(…, { link: true })`.
import { addressParams, itemOf as sidebarItemOf } from './address';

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
function itemPageOf(params: URLSearchParams): string | null {
  for (const key of ['taskpage', 'docpage', 'review'] as const) {
    const value = params.get(key);
    if (value !== null) return `${key}:${value}`;
  }
  return null;
}

/** Whether going from `from` to `to` leaves a frozen tab (and so opens in a new tab), rather than changing it in place */
export function leavesFrozen(from: string, to: string): boolean {
  const [a, b] = [addressParams(from), addressParams(to)];
  return scopeOf(a) !== scopeOf(b) || sidebarItemOf(from) !== sidebarItemOf(to) || itemPageOf(a) !== itemPageOf(b);
}
