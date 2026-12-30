import { tabProject, type AppTab } from './app-tabs.svelte';
import { pageLink } from './menu-actions';
import { newTabAddress } from './new-tab-clicks';

/** What a right-click is on */
export type MenuTarget =
  | { kind: 'text' }
  | { kind: 'selection'; text: string }
  | { kind: 'link'; address: string }
  | { kind: 'tab'; id: string }
  | { kind: 'project'; id: string }
  | { kind: 'workspace'; id: string }
  | { kind: 'page' };

/** The prefix of a title-bar tab's element ID (AppTitleBar's `idPrefix`) */
export const TAB_ID_PREFIX = 'app-tab-';

/** What a right-click on `target` is on, from the page at `address`; `selected`, the text selected now */
export function menuTargetAt(target: Element | null, address: string, selected = ''): MenuTarget {
  if (target?.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]'))
    return { kind: 'text' };
  const workspace = target?.closest<HTMLElement>('[data-workspace-menu]')?.dataset.workspaceMenu;
  if (workspace) return { kind: 'workspace', id: workspace };
  const button = target?.closest('button');
  const listedButton = button?.closest<HTMLElement>('[data-project-menu]');
  if (button && listedButton?.dataset.projectMenu) return { kind: 'project', id: listedButton.dataset.projectMenu };
  if (selected.trim()) return { kind: 'selection', text: selected };
  const tab = target?.closest<HTMLElement>(`[role="tab"][id^="${TAB_ID_PREFIX}"]`);
  if (tab) return { kind: 'tab', id: tab.id.slice(TAB_ID_PREFIX.length) };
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

/** What a strip's tab menu does beyond the sidebar's */
export interface StripMenu {
  /** A new tab right of tab `id`, on the top zoom level, shown */
  newTabRight(id: string): void;
  reopen(): void;
  canReopen(): boolean;
}

/** What the menus act on: the window's tabs and the page (in tests, stand-ins) */
export interface MenuDeps {
  /** The window's tabs, in order */
  tabs(): readonly AppTab[];
  /** Open `address` here, in the tab shown */
  go(address: string): void;
  /** A new tab at `address`; in the `background`, right of this one; a tab already showing it is shown instead
   * (ATM-1118) */
  openTab(address: string, background?: boolean): void;
  /** A copy of a tab at `address`, a new tab whatever tab shows it already (ATM-1118) */
  duplicateTab(address: string): void;
  closeTab(id: string): void;
  /** A new window at `address`; whether it opened */
  openWindow(address: string): Promise<boolean>;
  /** Pin tab `id`, or unpin it (ATM-807, ATM-808) */
  pinTab?(id: string, pinned: boolean): void;
  /** Freeze tab `id`, or unfreeze it (ATM-890): frozen, its links open in new tabs */
  freezeTab?(id: string, frozen: boolean): void;
  /** Project `id`'s workspace items: Add to, Move to, Remove from (ATM-845, workspaces/project-menu.ts) */
  projectItems?(id: string): MenuItem[];
  /** Workspace `id`'s items: Edit, Move left / right, Delete (ATM-884, workspaces/workspace-menu.ts) */
  workspaceItems?(id: string): MenuItem[];
  /** The zoom shell's strip (docs/zoom-shell-tabs-design.md §5): a tab's menu has New Tab to the Right, Close Tabs to
   * the Right and Reopen Closed Tab */
  strip?: StripMenu;
  copy(text: string): Promise<void>;
  canGo(delta: -1 | 1): boolean;
  back(): void;
  forward(): void;
  reload(): void;
}

const copyLink = (deps: MenuDeps, address: string) => () =>
  void deps.copy(pageLink(address)).catch((e: unknown) => console.error('Copying the link failed:', e));

const pageItems = (deps: MenuDeps, separated = false): MenuItem[] => [
  { id: 'back', label: 'Back', disabled: !deps.canGo(-1), separated, run: deps.back },
  { id: 'forward', label: 'Forward', disabled: !deps.canGo(1), run: deps.forward },
  { id: 'reload', label: 'Reload', run: deps.reload },
];

const projectOf = (address: string, deps: MenuDeps): MenuItem[] => {
  const project = tabProject(address);
  return project && deps.projectItems ? deps.projectItems(project) : [];
};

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
      if (tab.home !== undefined && !deps.strip)
        return [
          { id: 'open-tab', label: 'Open in New Tab', run: () => deps.duplicateTab(tab.address) },
          { id: 'copy-link', label: 'Copy Link', run: copyLink(deps, tab.address) },
          ...separatedFirst(projectOf(tab.address, deps)),
        ];
      const { pinTab, freezeTab, strip } = deps;
      const others = tabs.filter((t) => t.id !== tab.id && (strip || t.home === undefined) && !t.pinned);
      const right = tabs.slice(tabs.indexOf(tab) + 1).filter((t) => !t.pinned);
      const pinning: MenuItem[] = pinTab
        ? [
            tab.pinned
              ? { id: 'unpin', label: 'Unpin', run: () => pinTab(tab.id, false) }
              : { id: 'pin', label: 'Pin', run: () => pinTab(tab.id, true) },
          ]
        : [];
      const freezing: MenuItem[] = freezeTab
        ? [
            tab.frozen
              ? { id: 'unfreeze', label: 'Unfreeze', run: () => freezeTab(tab.id, false) }
              : { id: 'freeze', label: 'Freeze', run: () => freezeTab(tab.id, true) },
          ]
        : [];
      const opening: MenuItem[] = strip
        ? [{ id: 'new-tab-right', label: 'New Tab to the Right', run: () => strip.newTabRight(tab.id) }]
        : [];
      const closingMore: MenuItem[] = strip
        ? [
            {
              id: 'close-right',
              label: 'Close Tabs to the Right',
              disabled: right.length === 0,
              run: () => right.forEach((t) => deps.closeTab(t.id)),
            },
            { id: 'reopen', label: 'Reopen Closed Tab', disabled: !strip.canReopen(), run: () => strip.reopen() },
          ]
        : [];
      return [
        ...opening,
        ...pinning,
        ...freezing,
        { id: 'duplicate', label: 'Duplicate', run: () => deps.duplicateTab(tab.address) },
        {
          id: 'to-window',
          label: 'Move to New Window',
          run: () =>
            void deps.openWindow(tab.address).then((opened) => {
              if (opened) deps.closeTab(tab.id);
            }),
        },
        { id: 'copy-link', label: 'Copy Link', separated: true, run: copyLink(deps, tab.address) },
        ...separatedFirst(projectOf(tab.address, deps)),
        { id: 'close', label: 'Close', separated: true, run: () => deps.closeTab(tab.id) },
        {
          id: 'close-others',
          label: 'Close Other Tabs',
          disabled: others.length === 0,
          run: () => others.forEach((t) => deps.closeTab(t.id)),
        },
        ...closingMore,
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
