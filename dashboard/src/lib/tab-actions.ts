// What the atm app's tabs do (T-514): the tab strip's clicks and the menu's items (File ▸ New Tab, Close Tab, Reopen
// Closed Tab; Window ▸
// Next Tab, Previous Tab, Move Tab to New Window) both come here. Each changes the tab list (app-tabs.svelte.ts) and
// goes to the address it answers; closing the last tab closes the window.
import { appTabs, type AppTabs } from './app-tabs.svelte';
import { closeWindow, openWindow } from './api/shell';
import { navigate, rememberScroll, showTab } from './navigation';
import { forgetTab } from './tab-parked';
import type { Layout } from './appearance';
import { dashboard } from './state.svelte';

/** Where + (and File ▸ New Tab, ⌘T) opens a tab in the tab-focused layout: the chooser of scope and item (ATM-755) */
export const NEW_TAB_ADDRESS = '/new';
/** Where it opens one in the project-focused layout: All projects' Overview, whose chevron picks the project (ATM-804,
 * docs/tab-focused-layout-design.md §4) */
export const ALL_PROJECTS_ADDRESS = '/projects';

/** Where a new tab opens in `layout` */
export function newTabAddress(layout: Layout): string {
  return layout === 'tab' ? NEW_TAB_ADDRESS : ALL_PROJECTS_ADDRESS;
}

/** A click that asks for a new tab: ⌘-click, Ctrl-click or a middle click, as in a browser */
export function wantsNewTab(e: MouseEvent): boolean {
  return e.metaKey || e.ctrlKey || e.button === 1;
}

/** Whether such a click keeps the new tab in the background, as browsers do: all but ⇧⌘ (⇧Ctrl) brings it forward */
export function inBackground(e: MouseEvent): boolean {
  return !e.shiftKey;
}

export interface TabActions {
  /** A new tab at `address`, right of this one, shown; in the `background`, this one stays shown (ATM-698: ⌘-click and
   * a middle click; ⇧⌘-click brings it forward). Project-focused, a project that has a tab opens in it instead
   * (ATM-892). Without an address, the new tab's chooser of scope and item (`/new`: ATM-755), or project-focused All
   * projects' Overview (ATM-804), at the end of the strip (ATM-785) */
  open(address?: string, background?: boolean): void;
  select(id: string): void;
  /** Close tab `id`, the active one by default */
  close(id?: string): void;
  /** The tab closed last in the workspace shown, opened again and shown (ATM-889: ⇧⌘T); nothing when none is left */
  reopen(): void;
  step(step: 1 | -1): void;
  move(id: string, to: number): void;
  /** Tab `id` into the sidebar's Pinned section or its Open one, at place `at` there (ATM-807) */
  place(id: string, pinned: boolean, at?: number): void;
  /** Tab `id` frozen, or not (ATM-890): frozen, its links open in new tabs */
  freeze(id: string, frozen: boolean): void;
  /** The active tab into a window of its own */
  toWindow(): void;
}

/** What a window has to do for its tabs: in tests, stand-ins */
export interface TabWindow {
  /** Show the active tab, now at `address` */
  go(address: string): void;
  /** The tab shown is about to be left: it keeps where its page is scrolled */
  leave?(): void;
  closeWindow(): unknown;
  openWindow(address: string): Promise<boolean>;
  /** The layout shown, which says where a new tab opens */
  layout?(): Layout;
  /** A step in the tab shown to `address` (a link followed in place) */
  navigate?(address: string): void;
}

/** A tab shown as it was left, its history as it was (ATM-694): a switch adds to no history */
const window_: TabWindow = {
  go: () => showTab(),
  leave: rememberScroll,
  closeWindow,
  openWindow,
  layout: () => dashboard.layout,
  navigate: (address) => navigate(address),
};

/** The actions on `tabs`, in `win` */
export function tabActions(tabs: AppTabs = appTabs, win: TabWindow = window_): TabActions {
  const go = (address: string | null | undefined) => {
    if (address === null) void win.closeWindow();
    else if (address !== undefined) win.go(address);
  };
  /** The tab shown is left (a switch, a new tab): before the tabs change, so its own entry keeps its scroll */
  const leaving = <T>(change: () => T): T => {
    win.leave?.();
    return change();
  };
  return {
    open: (address, background = false) => {
      // A new tab (+, File ▸ New Tab, ⌘T): the chooser, or All projects project-focused, at the end of the strip
      // (ATM-785, ATM-804)
      if (address === undefined) {
        go(leaving(() => tabs.append(newTabAddress(win.layout?.() ?? 'tab'))));
        return;
      }
      // Project-focused, roughly one tab per project (ATM-892, docs/tab-focused-layout-design.md §4): a project with a
      // tab opens there: this tab, in place; another, a step in its history, brought forward unless in the background
      const home = win.layout?.() === 'project' ? tabs.projectTab(address) : undefined;
      if (home && home.id === tabs.active) win.navigate?.(address);
      else if (home) {
        tabs.visit(home.id, address);
        if (!background) go(leaving(() => tabs.select(home.id)) ?? undefined);
      } else if (background) void tabs.open(address, true);
      else go(leaving(() => tabs.open(address)));
    },
    select: (id) => go(id === tabs.active ? undefined : (leaving(() => tabs.select(id)) ?? undefined)),
    close: (id = tabs.active) => {
      // Its questions left open go with it (ATM-700)
      forgetTab(id);
      go(tabs.close(id));
    },
    reopen: () => {
      if (tabs.canReopen) go(leaving(() => tabs.reopen()));
    },
    step: (step) => go(leaving(() => tabs.step(step)) ?? undefined),
    move: (id, to) => tabs.move(id, to),
    place: (id, pinned, at) => tabs.place(id, pinned, at),
    freeze: (id, frozen) => tabs.freeze(id, frozen),
    toWindow: () => {
      const tab = tabs.current;
      if (!tab) return;
      void win.openWindow(tab.address).then((opened) => {
        if (opened) go(tabs.close(tab.id));
      });
    },
  };
}
