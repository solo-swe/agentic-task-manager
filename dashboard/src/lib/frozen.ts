import { addressParams, itemOf as sidebarItemOf } from './address';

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
          : params.has('settings')
            ? 'settings'
            : params.has('help')
              ? 'help'
              : 'other';
  return `${workspace}|${scope}`;
}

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

/** Whether going from `from` to `to` leaves a Projects row (ATM-904, docs/ui-simplification-design.md §3.2), and so
 * opens in a new tab: another scope, or an item's own page (a review, a document, a task's page). Unlike a frozen tab,
 * a step between the row's own tabs (its Kanban to its Code Reviews) stays in it, and so does Back from a page it
 * opened before it was a row */
export function leavesRow(from: string, to: string): boolean {
  const [a, b] = [addressParams(from), addressParams(to)];
  const page = itemPageOf(b);
  return scopeOf(a) !== scopeOf(b) || (page !== null && page !== itemPageOf(a));
}
