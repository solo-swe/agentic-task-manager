// atm's own right-click menus in the app (ATM-699, docs/tabs-and-navigation-design.md §4.5): on a link, card or row,
// on a title-bar tab, on selected text, and elsewhere. WebKit's own menu is turned off in the app (its Reload would
// load the page's route, not the app's page, ATM-584), except in a field you type in, where the system's Cut, Copy and
// Paste stay. Selected text gets atm's menu with Copy (WebKit's would bring its Reload back). The browser keeps its own
// menus. This module says what a right-click is on and which items its menu has; ui/AppContextMenu.svelte shows them.
import { tabProject, type AppTab } from './app-tabs.svelte';
import { pageLink } from './menu-actions';
import { newTabAddress } from './new-tab-clicks';

/** What a right-click is on */
export type MenuTarget =
  /** A field you type in: the system's menu (Cut, Copy, Paste), not atm's */
  | { kind: 'text' }
  /** Text selected on the page, outside a field: atm's menu, Copy first */
  | { kind: 'selection'; text: string }
  /** A link, card or row to one of the dashboard's pages, by the address it opens */
  | { kind: 'link'; address: string }
  /** A title-bar tab, by its ID */
  | { kind: 'tab'; id: string }
  /** A project where it is listed (New Tab's chooser, All projects' cards and chips: `data-project-menu`), by its ID
   * (ATM-845) */
  | { kind: 'project'; id: string }
  /** A workspace's mark in the sidebar's switcher, or its entry in the switcher's `⋯` (`data-workspace-menu`), by its
   * ID (ATM-884) */
  | { kind: 'workspace'; id: string }
  /** Anywhere else */
  | { kind: 'page' };

/** The prefix of a title-bar tab's element ID (AppTitleBar's `idPrefix`) */
export const TAB_ID_PREFIX = 'app-tab-';

/** What a right-click on `target` is on, from the page at `address`; `selected`, the text selected now */
export function menuTargetAt(target: Element | null, address: string, selected = ''): MenuTarget {
  if (target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]'))
    return { kind: 'text' };
  // A workspace's mark or entry (ATM-884), before any selection: WebKit selects the word a right-click lands on
  const workspace = target?.closest<HTMLElement>('[data-workspace-menu]')?.dataset.workspaceMenu;
  if (workspace) return { kind: 'workspace', id: workspace };
  // A project's button (New Tab's row, a chip): WebKit selects the word a right-click lands on, which isn't a
  // selection the user made
  const button = target?.closest('button');
  const listedButton = button?.closest<HTMLElement>('[data-project-menu]');
  if (button && listedButton?.dataset.projectMenu) return { kind: 'project', id: listedButton.dataset.projectMenu };
  if (selected.trim()) return { kind: 'selection', text: selected };
  const tab = target?.closest<HTMLElement>(`[role="tab"][id^="${TAB_ID_PREFIX}"]`);
  if (tab) return { kind: 'tab', id: tab.id.slice(TAB_ID_PREFIX.length) };
  // A project where it is listed (its card, its chip on a task's card), unless the click is on a link inside it
  const listed = target?.closest<HTMLElement>('[data-project-menu]');
  const anchor = target?.closest('a[href]');
  if (listed?.dataset.projectMenu && !(anchor && listed.contains(anchor)))
    return { kind: 'project', id: listed.dataset.projectMenu };
  const link = newTabAddress(target, address);
  if (link) return { kind: 'link', address: link };
  return { kind: 'page' };
}

/** One item of a menu: what it says, and what it does; a disabled one does nothing */
export interface MenuItem {
  id: string;
  label: string;
  disabled?: boolean;
  /** A line before it, between the menu's groups */
  separated?: boolean;
  run(): void;
  /** A submenu (▸) in its place: its items, and `run` does nothing (ATM-845) */
  items?: MenuItem[];
}

/** What the menus act on: the window's tabs and the page (in tests, stand-ins) */
export interface MenuDeps {
  /** The window's tabs, in order */
  tabs(): readonly AppTab[];
  /** Open `address` here, in the tab shown */
  go(address: string): void;
  /** A new tab at `address` (the overview's by default); in the `background`, right of this one */
  openTab(address?: string, background?: boolean): void;
  closeTab(id: string): void;
  /** A new window at `address`; whether it opened */
  openWindow(address: string): Promise<boolean>;
  /** Whether the app shows the tab-focused layout: only there a tab can be pinned, frozen or duplicated; project-focused
   * keeps roughly one tab per project (ATM-892, docs/tab-focused-layout-design.md §4) */
  tabFocused?(): boolean;
  /** Pin tab `id`, or unpin it (ATM-807, ATM-808): tab-focused only */
  pinTab?(id: string, pinned: boolean): void;
  /** Freeze tab `id`, or unfreeze it (ATM-890): frozen, its links open in new tabs */
  freezeTab?(id: string, frozen: boolean): void;
  /** Project `id`'s workspace items: Add to, Move to, Remove from (ATM-845, workspaces/project-menu.ts) */
  projectItems?(id: string): MenuItem[];
  /** Workspace `id`'s items: Edit, Move left / right, Delete (ATM-884, workspaces/workspace-menu.ts) */
  workspaceItems?(id: string): MenuItem[];
  copy(text: string): Promise<void>;
  canGo(delta: -1 | 1): boolean;
  back(): void;
  forward(): void;
  reload(): void;
}

const copyLink = (deps: MenuDeps, address: string) => () =>
  void deps.copy(pageLink(address)).catch((e: unknown) => console.error('Copying the link failed:', e));

/** Back, Forward and Reload, for this tab */
const pageItems = (deps: MenuDeps, separated = false): MenuItem[] => [
  { id: 'back', label: 'Back', disabled: !deps.canGo(-1), separated, run: deps.back },
  { id: 'forward', label: 'Forward', disabled: !deps.canGo(1), run: deps.forward },
  { id: 'reload', label: 'Reload', run: deps.reload },
];

/** The workspace items of the project a tab at `address` shows (its project's page; none for another page) */
const projectOf = (address: string, deps: MenuDeps): MenuItem[] => {
  const project = tabProject(address);
  return project && deps.projectItems ? deps.projectItems(project) : [];
};

/** `items` as a group of their own: a line before the first */
const separatedFirst = (items: MenuItem[]): MenuItem[] =>
  items.map((item, at) => (at === 0 ? { ...item, separated: true } : item));

/** The items of the menu for `target`; none in a field (the system's menu shows) */
export function menuItems(target: MenuTarget, deps: MenuDeps): MenuItem[] {
  switch (target.kind) {
    case 'text':
      return [];
    case 'selection': {
      const { text } = target;
      const copy = () => void deps.copy(text).catch((e: unknown) => console.error('Copying the text failed:', e));
      return [{ id: 'copy', label: 'Copy', run: copy }, ...pageItems(deps, true)];
    }
    case 'link': {
      const { address } = target;
      return [
        { id: 'open', label: 'Open', run: () => deps.go(address) },
        { id: 'open-tab', label: 'Open in New Tab', run: () => deps.openTab(address, true) },
        { id: 'open-window', label: 'Open in New Window', run: () => void deps.openWindow(address) },
        { id: 'copy-link', label: 'Copy Link', separated: true, run: copyLink(deps, address) },
      ];
    }
    case 'tab': {
      const tabs = deps.tabs();
      const tab = tabs.find((t) => t.id === target.id);
      if (!tab) return [];
      // A Projects row (ATM-904, docs/ui-simplification-design.md §3.1): always there, so no Close, Pin or Freeze; a
      // copy of it in Open, its link, and its project's workspace items
      if (tab.home !== undefined)
        return [
          { id: 'open-tab', label: 'Open in New Tab', run: () => deps.openTab(tab.address) },
          { id: 'copy-link', label: 'Copy Link', run: copyLink(deps, tab.address) },
          ...separatedFirst(projectOf(tab.address, deps)),
        ];
      // Project-focused (ATM-892): no pinning, freezing or duplicating; the pinned tabs are ordinary tabs there
      const tabFocused = deps.tabFocused?.() ?? true;
      // Close Other Tabs leaves the pinned ones, as browsers do (tab-focused), and the Projects rows, which never close
      const others = tabs.filter((t) => t.id !== tab.id && t.home === undefined && !(tabFocused && t.pinned));
      const { pinTab, freezeTab } = tabFocused ? deps : {};
      const pinning: MenuItem[] = pinTab
        ? [
            tab.pinned
              ? { id: 'unpin', label: 'Unpin', run: () => pinTab(tab.id, false) }
              : { id: 'pin', label: 'Pin', run: () => pinTab(tab.id, true) },
          ]
        : [];
      // ATM-890: a frozen tab stays as it is, its links opening in new tabs
      const freezing: MenuItem[] = freezeTab
        ? [
            tab.frozen
              ? { id: 'unfreeze', label: 'Unfreeze', run: () => freezeTab(tab.id, false) }
              : { id: 'freeze', label: 'Freeze', run: () => freezeTab(tab.id, true) },
          ]
        : [];
      return [
        ...pinning,
        ...freezing,
        { id: 'new-tab', label: 'New Tab', run: () => deps.openTab() },
        ...(tabFocused ? [{ id: 'duplicate', label: 'Duplicate', run: () => deps.openTab(tab.address) }] : []),
        {
          id: 'to-window',
          label: 'Move to New Window',
          run: () =>
            void deps.openWindow(tab.address).then((opened) => {
              if (opened) deps.closeTab(tab.id);
            }),
        },
        { id: 'copy-link', label: 'Copy Link', separated: true, run: copyLink(deps, tab.address) },
        // A project's tab: its workspace items (ATM-845)
        ...separatedFirst(projectOf(tab.address, deps)),
        { id: 'close', label: 'Close', separated: true, run: () => deps.closeTab(tab.id) },
        {
          id: 'close-others',
          label: 'Close Other Tabs',
          disabled: others.length === 0,
          run: () => others.forEach((t) => deps.closeTab(t.id)),
        },
      ];
    }
    case 'project': {
      const items = deps.projectItems?.(target.id) ?? [];
      return items.length ? items : pageItems(deps);
    }
    case 'workspace': {
      const items = deps.workspaceItems?.(target.id) ?? [];
      return items.length ? items : pageItems(deps);
    }
    case 'page':
      return pageItems(deps);
  }
}
