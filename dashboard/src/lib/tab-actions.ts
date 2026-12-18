// What the atm app's tabs do (T-514): the sidebar's clicks, the menu's items (File ▸ Close Tab, Reopen Closed Tab;
// Window ▸ Next Tab, Previous Tab, Move Tab to New Window) and ⌘1 to ⌘9 (the Projects rows, ATM-961) all come here. Each changes the tab list (app-tabs.svelte.ts) and
// goes to the address it answers; closing the last tab closes the window.
import { appTabs, isRow, type AppTabs } from './app-tabs.svelte';
import { closeWindow, openWindow } from './api/shell';
import { rememberScroll, showTab } from './navigation';
import { forgetTab } from './tab-parked';

/** A click that asks for a new tab: ⌘-click, Ctrl-click or a middle click, as in a browser */
export function wantsNewTab(e: MouseEvent): boolean {
  return e.metaKey || e.ctrlKey || e.button === 1;
}

/** The Projects row a key selects (ATM-961, docs/ui-simplification-design.md §3.3): ⌘1 to ⌘9 (Ctrl elsewhere), with
 * no other modifier, the row's number from 1; none for any other key */
export function rowNumberOf(
  e: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>,
): number | null {
  if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || !/^[1-9]$/.test(e.key)) return null;
  return Number(e.key);
}

/** Whether such a click keeps the new tab in the background, as browsers do: all but ⇧⌘ (⇧Ctrl) brings it forward */
export function inBackground(e: MouseEvent): boolean {
  return !e.shiftKey;
}

export interface TabActions {
  /** A new tab at `address`, right of this one, shown; in the `background`, this one stays shown (ATM-698: ⌘-click and
   * a middle click; ⇧⌘-click brings it forward). A tab already showing it is shown instead, the first in the sidebar's
   * order (ATM-1118), background or not */
  open(address: string, background?: boolean): void;
  /** A new tab at `address`, right of this one, shown, whatever tab shows it already: a tab's Duplicate, a Projects
   * row's Open in New Tab (ATM-1118) */
  duplicate(address: string): void;
  select(id: string): void;
  /** The `n`th Projects row of the workspace shown, from 1 (⌘1 to ⌘9, ATM-961), shown; nothing past the last */
  selectRow(n: number): void;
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
}

/** A tab shown as it was left, its history as it was (ATM-694): a switch adds to no history */
const window_: TabWindow = {
  go: () => showTab(),
  leave: rememberScroll,
  closeWindow,
  openWindow,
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
  const select = (id: string) => go(id === tabs.active ? undefined : (leaving(() => tabs.select(id)) ?? undefined));
  return {
    open: (address, background = false) => {
      const there = tabs.showing(address);
      if (there) select(there.id);
      else if (background) void tabs.open(address, true);
      else go(leaving(() => tabs.open(address)));
    },
    duplicate: (address) => go(leaving(() => tabs.open(address))),
    select,
    selectRow: (n) => {
      const row = tabs.shown.filter(isRow)[n - 1];
      if (row && row.id !== tabs.active) go(leaving(() => tabs.select(row.id)) ?? undefined);
    },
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
