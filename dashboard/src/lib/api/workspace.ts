/** The workspace every project atm meets joins, always there */
export const DEFAULT_WORKSPACE = 'default';

let current = DEFAULT_WORKSPACE;

/** The workspace requests go to */
export function apiWorkspace(): string {
  return current;
}

/** Send requests to workspace `id` from now on */
export function setApiWorkspace(id: string) {
  current = id || DEFAULT_WORKSPACE;
}

/** The v2 routes' prefix for the current workspace, or null for `default` (its routes are the v1 ones) */
export function workspacePrefix(): string | null {
  return current === DEFAULT_WORKSPACE ? null : `/api/v2/workspaces/${encodeURIComponent(current)}`;
}
