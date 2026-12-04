// A workspace's right-click items (ATM-843, ATM-884): a mark at the sidebar's bottom, or a workspace in its `⋯`. Shown
// by the app's own right-click menu (ui/AppContextMenu.svelte, lib/context-menus.ts), so it looks and works as every
// other right-click menu: Edit workspace… (the Workspaces screen, on it), Move left / right (a place along the
// switcher's order), Delete workspace… (the screen, asking; never `default`).
import type { MenuItem } from '../context-menus';
import { stepOrder } from '../workspace-screen';

/** What the items act on: the workspaces' order, the screen, and a move (in tests, stand-ins) */
export interface WorkspaceMenuDeps {
  /** The workspaces' IDs, in the switcher's order */
  ids(): readonly string[];
  /** The Workspaces screen on workspace `id`; `deleting`, asking to delete it */
  screen(id: string, deleting: boolean): void;
  /** Workspace `id` moved before workspace `before` (null: last) */
  move(id: string, order: { before: string | null }): void;
}

/** Workspace `id`'s items; none for a workspace the order doesn't have */
export function workspaceItems(id: string, deps: WorkspaceMenuDeps): MenuItem[] {
  const ids = deps.ids();
  if (!ids.includes(id)) return [];
  const step = (by: 1 | -1) => stepOrder(ids, id, by);
  const along = (by: 1 | -1) => () => {
    const order = step(by);
    if (order) deps.move(id, order);
  };
  const items: MenuItem[] = [
    { id: 'edit', label: 'Edit workspace…', run: () => deps.screen(id, false) },
    { id: 'left', label: 'Move left', disabled: !step(-1), run: along(-1) },
    { id: 'right', label: 'Move right', disabled: !step(1), run: along(1) },
  ];
  if (id !== 'default')
    items.push({ id: 'delete', label: 'Delete workspace…', separated: true, run: () => deps.screen(id, true) });
  return items;
}
