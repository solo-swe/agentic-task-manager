// The atm app's tabs (T-514, docs/tabs-and-navigation-design.md §4.1): a tab is a place with its own history. The
// window has one page and one dashboard state; switching tabs shows the tab as it was left (adding to no history), and
// Back and Forward walk the active tab's (ATM-694). Kept per window for its page's life, and over a reload
// (sessionStorage is the window's own).
//
// Tabs per workspace (ATM-842, docs/workspaces-sidebar-design.md §3): a tab is in the workspace its address names. In
// the app the window shows one workspace's tabs at a time (`perWorkspace`), and switching shows the other's, as it
// left them, closing nothing. **Pinned tabs belong to the workspace:** the app shares them between its
// windows (`onPins` reports a change, `syncPins` takes one from another window). **Open tabs belong to the window.**
import { addressParams, namesNewTab, sameAddress, withWorkspace, workspaceOf } from './address';
import type { KeptTabs } from './api/shell';
import type { HistoryEntry, TabHistory } from './navigation';
import { getPref, setPref } from './prefs';
import { withProject } from './routes';
import { withView, type ViewId } from './tabs';

/** The workspace an address without `/w/<w>` is in */
const DEFAULT_WORKSPACE = 'default';
/** Where a tab opened for a workspace with none shown starts, in that workspace (ATM-842), until its Projects rows are
 * there: All Projects */
const ALL_PROJECTS = '/projects';

/** The pinned tabs as the app shares them between its windows (ATM-842): each workspace's addresses, in order */
export type Pins = Record<string, string[]>;

/** A tab: its ID (never reused in the window), the address it shows, and its own history (ATM-694,
 * docs/tabs-and-navigation-design.md §4.1): the entries it went through and where it is in them. `address` is always
 * the current entry's */
export interface AppTab {
  id: string;
  address: string;
  history: { entries: HistoryEntry[]; at: number };
  /** Pinned (ATM-807, docs/tab-focused-layout-design.md §5.1): in the sidebar's Pinned section, before the open tabs.
   * The pinned tabs always come first in the list */
  pinned?: boolean;
  /** Frozen (ATM-890, lib/frozen.ts): it stays as it is; a link followed in it opens in a new tab */
  frozen?: boolean;
  /** A Projects row (ATM-904, docs/ui-simplification-design.md §3.1): the project it is the row of, or `ALL_PROJECTS_ROW`.
   * A row is its workspace's: always there, before the pinned tabs, never closed, pinned or frozen by hand, in the
   * workspace's order (`syncRows`); it keeps the project's own tabs, and a step out of them opens a new tab
   * (lib/frozen.ts `leavesRow`) */
  home?: string;
}

/** The All Projects row's `home` (no project ID has a `*`) */
export const ALL_PROJECTS_ROW = '*';

/** Where row `home` of workspace `workspace` starts: the project on `tab`, the one it was last on (ATM-1074), else
 * with no tab named, so it opens on the first one shown (ATM-903); or All Projects */
export function rowAddress(workspace: string, home: string, tab: ViewId | null = null): string {
  const all = withWorkspace(ALL_PROJECTS, workspace);
  if (home === ALL_PROJECTS_ROW) return all;
  const project = withProject(all, home);
  return tab ? withView(project, tab) : project;
}

/** The tab a project's new row starts on (`rowAddress`): the one it was last on, or none for its first */
export type RowStart = (home: string) => ViewId | null;

/** Whether `tab` is a Projects row */
export const isRow = (tab: AppTab): boolean => tab.home !== undefined;

/** The Projects row a tab at `address` would be, as an earlier version's tabs are upgraded (ATM-961,
 * docs/ui-simplification-design.md §7): one of a project's tabs is that project's row, one of All Projects' tabs the
 * All Projects row; a page of its own (a review, a document, a task's page) and anything else, none */
export function rowHomeOf(address: string): string | null {
  const params = addressParams(address);
  if (['taskpage', 'docpage', 'review'].some((key) => params.has(key))) return null;
  const project = params.get('project');
  if (project) return project;
  return params.has('overview') ? ALL_PROJECTS_ROW : null;
}

/** Where the frozen tabs' addresses are kept across restarts (ATM-890): the app's prefs; in tests, a stand-in */
export interface FrozenStore {
  get(): string[];
  set(addresses: string[]): void;
}

/** Where the page each workspace showed last is kept across restarts (ATM-1258), by workspace: the app's prefs; in
 * tests, a stand-in */
export interface ShownStore {
  get(): Record<string, string>;
  set(shown: Record<string, string>): void;
}

/** A tab's history, starting at `address` */
const historyAt = (address: string): AppTab['history'] => ({ entries: [{ address, state: {} }], at: 0 });

/** A tab kept by an older page (no history): its address its one entry */
function withHistory(tab: Partial<AppTab> & { id: string; address: string }): AppTab {
  const history = tab.history;
  const usable =
    history &&
    Array.isArray(history.entries) &&
    history.entries.length > 0 &&
    history.at >= 0 &&
    history.at < history.entries.length;
  return {
    id: tab.id,
    address: tab.address,
    history: usable ? history : historyAt(tab.address),
    ...(typeof tab.home === 'string'
      ? { home: tab.home }
      : { ...(tab.pinned ? { pinned: true } : {}), ...(tab.frozen ? { frozen: true } : {}) }),
  };
}

/** The list in its sections, each in its own order: the rows, the pinned tabs, the open ones (a list kept by an older
 * page may mix them) */
function inSections(tabs: AppTab[]): AppTab[] {
  return [
    ...tabs.filter(isRow),
    ...tabs.filter((t) => !isRow(t) && t.pinned),
    ...tabs.filter((t) => !isRow(t) && !t.pinned),
  ];
}

/** How many entries a tab's history keeps: the oldest go first */
const HISTORY_LIMIT = 50;

/** How many closed tabs each workspace keeps to reopen (ATM-889): the oldest go first */
export const CLOSED_LIMIT = 25;

/** How many tabs the window remembers using, to go back to when the active one closes (ATM-1117): the oldest go first */
const USED_LIMIT = 100;

/** A tab closed, to reopen (ATM-889): the tab as it was (its address, its history, pinned or not), and the tab it was
 * before in the list, to go back there */
interface ClosedTab {
  tab: AppTab;
  before: string | null;
}

/** Where the tabs are kept over a reload */
const STORE = 'atm-app-tabs';

/** What a tab shows: the project its address names, if any */
export function tabProject(address: string): string | null {
  return addressParams(address).get('project');
}

/** The workspace tab `tab` is in: the one its address names */
const tabWorkspace = (tab: AppTab) => workspaceOf(tab.address);

export class AppTabs implements TabHistory {
  tabs = $state<AppTab[]>([]);
  active = $state('');
  /** The workspace the window shows (ATM-842) */
  workspace = $state(DEFAULT_WORKSPACE);
  /** Whether only the workspace's tabs are shown and switched among: the app's (ATM-842) */
  perWorkspace = $state(false);
  #next = 1;
  #storage: Storage | null;
  /** The tab each workspace showed when the window left it (nothing drawn reads it: a plain record) */
  #activeIn: Record<string, string> = {};
  /** Each workspace's pinned addresses as last reported to the app, or taken from it: a change is reported once */
  #reported: Record<string, string> = {};
  /** Told when a workspace's pinned tabs change here (their addresses, in order), for the app to share them */
  #onPins: ((workspace: string, addresses: string[]) => void) | null = null;
  /** The tabs closed in this window, the latest last (ATM-889): each workspace's last CLOSED_LIMIT, kept over a reload,
   * not over a quit */
  closed = $state<ClosedTab[]>([]);
  /** The tabs shown in this window, the one used last last (ATM-1117: closing the active tab goes back to the one used
   * before it, as Firefox, Chrome and VS Code do). Not kept over a reload: the first close after one goes to a
   * neighbor. Nothing drawn reads it: a plain list */
  #used: string[] = [];

  /** Where the frozen tabs' addresses are kept across restarts (ATM-890) */
  #frozenStore: FrozenStore | null;

  /** Where the page each workspace showed last is kept across restarts (ATM-1258) */
  #shownStore: ShownStore | null;

  constructor(
    storage: Storage | null = null,
    frozenStore: FrozenStore | null = null,
    shownStore: ShownStore | null = null,
  ) {
    this.#storage = storage;
    this.#frozenStore = frozenStore;
    this.#shownStore = shownStore;
  }

  /** Freeze tab `id` (ATM-890: it stays as it is; its links open in new tabs), or unfreeze it */
  freeze(id: string, frozen: boolean) {
    const tab = this.tabs.find((t) => t.id === id);
    // A row is always as frozen as it can be (ATM-904)
    if (!tab || isRow(tab) || !!tab.frozen === frozen) return;
    if (frozen) tab.frozen = true;
    else delete tab.frozen;
    this.#keepFrozen();
    this.#save();
  }

  /** The frozen tabs' addresses, kept across restarts: a tab the app brings back at one of them is frozen again */
  #keepFrozen() {
    this.#frozenStore?.set(this.tabs.filter((t) => t.frozen).map((t) => t.address));
  }

  /** The tabs the app brought back (a restart) at a frozen address, frozen again */
  #refreeze() {
    const kept = this.#frozenStore?.get() ?? [];
    for (const tab of this.tabs) if (kept.includes(tab.address)) tab.frozen = true;
  }

  /** Tell `report` whenever a workspace's pinned tabs change in this window: which, and their addresses in order */
  onPins(report: ((workspace: string, addresses: string[]) => void) | null) {
    this.#onPins = report;
  }

  /** Start with those the app brings back (as it starts, T-518, or after its Reload, ATM-584, which loads the page at
   * the app's root), answering the active one's address, to go to; else with the tabs kept over a reload of the page
   * itself, the active one following `address`; else with one tab at `address`. `pins`: the workspaces' pinned tabs,
   * as the app shares them (ATM-842), first in the list */
  start(address: string, restored: KeptTabs | null = null, pins: Pins | null = null): string | null {
    if (restored && (restored.addresses.length > 0 || pinsIn(pins) > 0)) {
      // The first `pinned` of an older file's are pinned (ATM-808); the app's own pins come first
      const tab = (a: string, pinned: boolean): AppTab => ({
        id: `t${this.#next++}`,
        address: a,
        history: historyAt(a),
        ...(pinned ? { pinned: true } : {}),
      });
      const shared = Object.entries(pins ?? {}).flatMap(([, addresses]) => addresses.map((a) => tab(a, true)));
      const kept = restored.addresses.map((a, at) => tab(a, at < (restored.pinned ?? 0)));
      this.tabs = inSections([...shared, ...kept]);
      this.#refreeze();
      this.workspace = restored.workspace ?? workspaceOf(kept[restored.active]?.address ?? address);
      const pinnedHere = shared.filter((t) => tabWorkspace(t) === this.workspace);
      const chosen =
        (restored.active_pinned !== null && restored.active_pinned !== undefined
          ? pinnedHere[restored.active_pinned]
          : kept[restored.active]) ??
        this.shown[0] ??
        null;
      this.#rememberPins();
      if (!chosen) {
        // Nothing in the workspace shown: All Projects there, until its rows are in
        return this.append(withWorkspace(ALL_PROJECTS, this.workspace));
      }
      this.active = chosen.id;
      this.#save();
      return this.current!.address;
    }
    try {
      const kept = JSON.parse(this.#storage?.getItem(STORE) ?? 'null') as {
        tabs: AppTab[];
        active: string;
        workspace?: string;
        closed?: ClosedTab[];
      } | null;
      if (kept && kept.tabs.length > 0 && kept.tabs.some((t) => t.id === kept.active)) {
        this.tabs = inSections(kept.tabs.map(withHistory));
        this.active = kept.active;
        this.workspace = kept.workspace ?? workspaceOf(this.current?.address ?? address);
        this.closed = Array.isArray(kept.closed)
          ? kept.closed
              .filter((c) => c?.tab?.id && typeof c.tab.address === 'string')
              .map((c) => ({
                tab: withHistory(c.tab),
                before: typeof c.before === 'string' ? c.before : null,
              }))
          : [];
        const ids = [...kept.tabs, ...this.closed.map((c) => c.tab)].map((t) => Number(t.id.replace(/\D/g, '')) || 0);
        this.#next = Math.max(...ids) + 1;
        this.#rememberPins();
        this.follow(address);
        // The pins as the app has them now (another window may have changed them meanwhile)
        for (const [w, addresses] of Object.entries(pins ?? {})) this.syncPins(w, addresses);
        return null;
      }
    } catch {
      // nothing kept, or nothing readable: a fresh start
    }
    this.tabs = [];
    this.workspace = workspaceOf(address);
    for (const [w, addresses] of Object.entries(pins ?? {})) this.syncPins(w, addresses);
    this.open(address);
    return null;
  }

  /** The tabs as the app keeps them for the next start (T-518): the open ones' addresses, in order, and the active one's
   * place among them; or, when a pinned tab is active, its place among its workspace's pinned (ATM-842: the pinned are
   * the app's, kept apart); and the workspace shown */
  get kept(): KeptTabs {
    const open = this.tabs.filter((t) => !t.pinned && !isRow(t));
    const current = this.current;
    const pinnedThere = current?.pinned
      ? this.tabs.filter((t) => t.pinned && tabWorkspace(t) === tabWorkspace(current))
      : [];
    return {
      addresses: open.map((t) => t.address),
      active: Math.max(
        0,
        open.findIndex((t) => t.id === this.active),
      ),
      pinned: 0,
      workspace: this.workspace,
      active_pinned: current?.pinned ? pinnedThere.indexOf(current) : null,
    };
  }

  /** The tabs the window shows: the workspace's (ATM-842) */
  get shown(): AppTab[] {
    return this.perWorkspace ? this.tabs.filter((t) => tabWorkspace(t) === this.workspace) : this.tabs;
  }

  /** The first tab of the workspace shown, in the sidebar's order, that shows what `address` does (ATM-1118,
   * `sameAddress`); none when no tab does */
  showing(address: string): AppTab | undefined {
    return this.shown.find((t) => sameAddress(t.address, address));
  }

  /** The active tab */
  get current(): AppTab | undefined {
    return this.tabs.find((t) => t.id === this.active);
  }

  /** The page moved without the tab's history (its first address written another way, a move of the router's own):
   * the active tab's current entry shows where it is now */
  follow(address: string) {
    const tab = this.current;
    if (tab && tab.address !== address) {
      tab.address = address;
      tab.history.entries[tab.history.at] = { ...tab.history.entries[tab.history.at], address };
      this.#moved();
    }
  }

  // The active tab's history (ATM-694): navigation.ts moves through it in the app, where the page's own history stays
  // one entry deep

  /** A step: the entry after the current one, those that were after it gone (as a browser's Forward is) */
  push(entry: HistoryEntry) {
    const tab = this.current;
    if (!tab) return;
    const entries = [...tab.history.entries.slice(0, tab.history.at + 1), entry].slice(-HISTORY_LIMIT);
    tab.history = { entries, at: entries.length - 1 };
    tab.address = entry.address;
    this.#moved();
  }

  /** The current entry, changed in place */
  replace(entry: HistoryEntry) {
    const tab = this.current;
    if (!tab) return;
    tab.history.entries[tab.history.at] = entry;
    tab.address = entry.address;
    this.#moved();
  }

  /** The entry `delta` steps from the current one (−1 Back, 1 Forward), now current; none past either end */
  go(delta: number): HistoryEntry | null {
    const tab = this.current;
    const to = tab ? tab.history.at + delta : -1;
    if (!tab || delta === 0 || to < 0 || to >= tab.history.entries.length) return null;
    tab.history = { ...tab.history, at: to };
    tab.address = tab.history.entries[to].address;
    this.#moved();
    return tab.history.entries[to];
  }

  /** Whether the active tab can go `delta` steps (Back disabled at its first entry) */
  canGo(delta: number): boolean {
    const tab = this.current;
    const to = tab ? tab.history.at + delta : -1;
    return !!tab && delta !== 0 && to >= 0 && to < tab.history.entries.length;
  }

  /** The active tab's current entry */
  entry(): HistoryEntry | null {
    const tab = this.current;
    return tab ? tab.history.entries[tab.history.at] : null;
  }

  /** Tab `id`, active or not, a step on to `address` in its own history (ATM-892: a link opened in its project's tab,
   * which may be in the background) */
  visit(id: string, address: string) {
    const tab = this.tabs.find((t) => t.id === id);
    if (!tab) return;
    const entries = [...tab.history.entries.slice(0, tab.history.at + 1), { address, state: {} }].slice(-HISTORY_LIMIT);
    tab.history = { entries, at: entries.length - 1 };
    tab.address = address;
    if (tab.pinned) this.#reportPins();
    if (tab.frozen) this.#keepFrozen();
    this.#save();
  }

  /** A new tab at `address`, after the active one, and active, its history starting there (Back disabled until it
   * moves). Its address, to go to */
  open(address: string): string;
  /** In the `background` (⌘-click, a middle click; ATM-698): right of the active one, which stays shown: nothing to
   * go to */
  open(address: string, background: boolean): string | undefined;
  open(address: string, background = false): string | undefined {
    const tab: AppTab = { id: `t${this.#next++}`, address, history: historyAt(address) };
    const at = this.tabs.findIndex((t) => t.id === this.active);
    // Beside its opener; an opener that is a row or pinned opens it first among the open tabs (a new tab is never
    // pinned)
    this.tabs.splice(at < 0 ? this.tabs.length : Math.max(at + 1, this.#openStart), 0, tab);
    if (background && at >= 0) {
      this.#save();
      return undefined;
    }
    this.#show(tab);
    this.#save();
    return address;
  }

  /** A new tab at `address`, after every other, and active (a tab opened from a link or duplicated goes beside its
   * opener, `open`), in the workspace shown (ATM-842). Its address, to go to */
  append(address: string): string {
    const there =
      this.perWorkspace && workspaceOf(address) !== this.workspace ? withWorkspace(address, this.workspace) : address;
    const tab: AppTab = { id: `t${this.#next++}`, address: there, history: historyAt(there) };
    this.tabs.push(tab);
    this.#show(tab);
    this.#save();
    return there;
  }

  /** Make tab `id` active. Its address, to go to; none for no such tab */
  select(id: string): string | null {
    const tab = this.tabs.find((t) => t.id === id);
    if (!tab) return null;
    this.#show(tab);
    this.#save();
    return tab.address;
  }

  /** The window to workspace `id` (ATM-842): the tab it showed there last; after a reload or a restart, the tab at the
   * page it showed last (ATM-1258), else that page opened again (its project's row, or All Projects', made now, which
   * its rows keep once they come; a page of its own, a new tab); else its first tab, else All Projects in it, opened
   * (its rows follow). Its address, to go to; none when it is the workspace shown already */
  switchTo(id: string): string | null {
    if (id === this.workspace) return null;
    this.#activeIn[this.workspace] = this.active;
    const left = this.current;
    if (left && this.#shownStore)
      this.#shownStore.set({ ...this.#shownStore.get(), [tabWorkspace(left)]: left.address });
    this.workspace = id;
    const shown = this.shown;
    const last = this.#shownStore?.get()[id];
    const tab =
      shown.find((t) => t.id === this.#activeIn[id]) ??
      (last ? (shown.find((t) => sameAddress(t.address, last)) ?? this.#rowAt(last, shown)) : undefined);
    if (tab) return this.select(tab.id);
    if (last && workspaceOf(last) === id) return this.#reopen(last);
    return shown[0] ? this.select(shown[0].id) : this.append(withWorkspace(ALL_PROJECTS, id));
  }

  /** The row of `shown` that the page at `address` is one of (its project's, or All Projects'), moved there */
  #rowAt(address: string, shown: AppTab[]): AppTab | undefined {
    const home = rowHomeOf(address);
    const row = home === null ? undefined : shown.find((t) => t.home === home);
    if (row && !sameAddress(row.address, address)) this.visit(row.id, address);
    return row;
  }

  /** The page at `address` of the workspace shown, opened again: as its row (its project's, or All Projects') when it
   * is one's, which the workspace's rows keep once they come (`syncRows`), else in a new tab. Its address, to go to */
  #reopen(address: string): string {
    const home = rowHomeOf(address);
    if (home === null) return this.append(address);
    const row: AppTab = { id: `t${this.#next++}`, address, history: historyAt(address), home };
    this.tabs = inSections([...this.tabs, row]);
    this.#show(row);
    this.#save();
    return address;
  }

  /** The tab `step` places after the active one (−1 before), round the end, among those shown: its address, to go to */
  step(step: 1 | -1): string | null {
    const shown = this.shown;
    if (shown.length < 2) return null;
    const at = shown.findIndex((t) => t.id === this.active);
    const to = (at + step + shown.length) % shown.length;
    return this.select(shown[to].id);
  }

  /** Close tab `id`. When it was active, the one taking its place among those shown is, and its address is the
   * answer, to go to: the one used last of those still open (ATM-1117: back to the board a review was opened from),
   * else its neighbor (the next, else the one before); the workspace's last tab closed opens All Projects in it while
   * other workspaces have tabs (ATM-842); `null` when it was the window's last tab (the window closes); `undefined`
   * when nothing else changes */
  close(id: string): string | null | undefined {
    const tab = this.tabs.find((t) => t.id === id);
    if (!tab || isRow(tab)) return undefined;
    const shownBefore = this.shown;
    const at = shownBefore.findIndex((t) => t.id === id);
    const place = this.tabs.indexOf(tab);
    this.#keepClosed(tab, this.tabs[place + 1]?.id ?? null);
    this.tabs.splice(place, 1);
    this.#used = this.#used.filter((u) => u !== id);
    if (tab.frozen) this.#keepFrozen();
    this.#reportPins();
    if (this.tabs.length === 0) {
      this.#save();
      return null;
    }
    if (id !== this.active) {
      this.#save();
      return undefined;
    }
    const shown = this.shown;
    if (shown.length === 0) return this.append(withWorkspace(ALL_PROJECTS, this.workspace));
    const before = [...this.#used].reverse().find((u) => shown.some((t) => t.id === u));
    return this.select(before ?? shown[Math.min(Math.max(at, 0), shown.length - 1)].id);
  }

  /** Whether a tab closed in the workspace shown can be reopened (ATM-889) */
  get canReopen(): boolean {
    return this.#lastClosed() >= 0;
  }

  /** The tab closed last in the workspace shown, opened again where it was (before the tab it was before, if that is
   * still there; else at its section's end), pinned if it was, with its own history, and shown (ATM-889: ⇧⌘T). Its
   * address, to go to; none when nothing closed is left */
  reopen(): string | undefined {
    const at = this.#lastClosed();
    if (at < 0) return undefined;
    const [{ tab: was, before }] = this.closed.splice(at, 1);
    // A new ID: IDs are never reused in the window; a tab closed before it, to go back before it, follows
    const tab: AppTab = { ...was, id: `t${this.#next++}` };
    for (const c of this.closed) if (c.before === was.id) c.before = tab.id;
    const next = before ? this.tabs.findIndex((t) => t.id === before) : -1;
    const [rows, count] = [this.rowCount, this.#openStart];
    const end = tab.pinned ? count : this.tabs.length;
    // Within its own section: a pinned one among the pinned, an open one among the open
    const place = next < 0 ? end : tab.pinned ? Math.max(rows, Math.min(next, count)) : Math.max(next, count);
    this.tabs.splice(place, 0, tab);
    this.#show(tab);
    if (tab.pinned) this.#reportPins();
    if (tab.frozen) this.#keepFrozen();
    this.#save();
    return tab.address;
  }

  /** Where in `closed` the last tab closed in the workspace shown is; −1 for none */
  #lastClosed(): number {
    for (let i = this.closed.length - 1; i >= 0; i--)
      if (!this.perWorkspace || tabWorkspace(this.closed[i].tab) === this.workspace) return i;
    return -1;
  }

  /** Tab `tab`, being closed, kept to reopen: a copy as it is, with the tab after it; its workspace keeps its latest */
  #keepClosed(tab: AppTab, before: string | null) {
    const copy = JSON.parse(JSON.stringify(tab)) as AppTab;
    const closed = [...this.closed, { tab: copy, before }];
    const there = tabWorkspace(copy);
    const same = closed.filter((c) => tabWorkspace(c.tab) === there);
    const over = same.length - CLOSED_LIMIT;
    this.closed = over > 0 ? closed.filter((c) => !same.slice(0, over).includes(c)) : closed;
  }

  /** Move tab `id` to place `to` (a drag along the strip), within its own section: a pinned tab stays among the pinned,
   * an open one among the open */
  move(id: string, to: number) {
    const at = this.tabs.findIndex((t) => t.id === id);
    if (at < 0 || isRow(this.tabs[at])) return;
    const [tab] = this.tabs.splice(at, 1);
    const [rows, pinned] = [this.rowCount, this.#openStart];
    const [low, high] = tab.pinned ? [rows, pinned] : [pinned, this.tabs.length];
    this.tabs.splice(Math.max(low, Math.min(to, high)), 0, tab);
    this.#reportPins();
    this.#save();
  }

  /** Move tab `id` to place `to` among the tabs shown (the strip's drag, ATM-842: the workspace's tabs), taking the
   * place of the one shown there, within its own section */
  moveShown(id: string, to: number) {
    const shown = this.shown;
    const from = shown.findIndex((t) => t.id === id);
    if (from < 0 || shown.length === 0 || isRow(shown[from])) return;
    const target = shown[Math.max(0, Math.min(to, shown.length - 1))];
    if (target.id === id) return;
    const at = this.tabs.findIndex((t) => t.id === id);
    const [tab] = this.tabs.splice(at, 1);
    const there = this.tabs.indexOf(target);
    this.tabs.splice(there, 0, tab);
    // Past the target when moving right, before it when moving left; then within its section as `move` keeps it
    this.move(id, to > from ? there + 1 : there);
  }

  /** How many tabs are pinned: they are the first ones after the rows */
  get pinnedCount(): number {
    return this.tabs.filter((t) => t.pinned && !isRow(t)).length;
  }

  /** How many tabs are rows (ATM-904): they are the first ones */
  get rowCount(): number {
    return this.tabs.filter(isRow).length;
  }

  /** Where the open tabs start: after the rows and the pinned */
  get #openStart(): number {
    return this.rowCount + this.pinnedCount;
  }

  /** Tab `id` into the Pinned section (`pinned`) or the Open one, at place `at` in it as the window shows it (ATM-807:
   * a drag between or within the sidebar's sections, Pin and Unpin): pinned at the end of the Pinned ones by default,
   * unpinned at the start of the open ones, next to where it was */
  place(id: string, pinned: boolean, at?: number) {
    const from = this.tabs.findIndex((t) => t.id === id);
    if (from < 0 || isRow(this.tabs[from])) return;
    const [tab] = this.tabs.splice(from, 1);
    if (pinned) tab.pinned = true;
    else delete tab.pinned;
    // The section as shown (tab-focused, the workspace's own), then where its `at`th is in the whole list
    const section = this.shown.filter((t) => !isRow(t) && !!t.pinned === pinned);
    const within = Math.max(0, Math.min(at ?? (pinned ? section.length : 0), section.length));
    const [rows, count] = [this.rowCount, this.#openStart];
    const before = section[within];
    const after = section[within - 1];
    const to = before
      ? this.tabs.indexOf(before)
      : after
        ? this.tabs.indexOf(after) + 1
        : pinned
          ? count
          : this.tabs.length;
    this.tabs.splice(pinned ? Math.max(rows, Math.min(to, count)) : Math.max(to, count), 0, tab);
    this.#reportPins();
    this.#save();
  }

  /** Workspace `workspace`'s Projects rows (ATM-904): one for each of `homes` (a project's ID, or
   * `ALL_PROJECTS_ROW`), in that order. A row already there keeps its tab (where it is, its history); a new one starts
   * at `rowAddress`, on the tab `start` gives (ATM-1074); one no longer listed goes (its project removed from the
   * workspace).
   *
   * `upgrade` (once per workspace, ATM-961, docs/ui-simplification-design.md §7): its tabs from an earlier version
   * become its rows: a tab at one of a project's tabs becomes that project's row, on that tab, the active one if there
   * are several, else the first, the others closed (`rowHomeOf`); All Projects' likewise; a New Tab is closed; a page
   * of its own stays where it is.
   *
   * When the tab shown went, the tab taking its place is shown: its address is the answer, to go to; else none */
  syncRows(workspace: string, homes: readonly string[], upgrade = false, start: RowStart = () => null): string | null {
    const theirs = (t: AppTab) => isRow(t) && tabWorkspace(t) === workspace;
    const here = this.tabs.filter(theirs);
    const activeBefore = this.active;
    const at = this.shown.findIndex((t) => t.id === this.active);
    const merged: Partial<Record<string, AppTab>> = upgrade ? this.#upgradeTabs(workspace, homes) : {};
    const upgraded = Object.keys(merged).length > 0;
    const fresh = (home: string): AppTab => {
      const address = rowAddress(workspace, home, home === ALL_PROJECTS_ROW ? null : start(home));
      return { id: `t${this.#next++}`, address, history: historyAt(address), home };
    };
    const rows = homes.map((home): AppTab => here.find((t) => t.home === home) ?? merged[home] ?? fresh(home));
    const same = !upgraded && rows.length === here.length && rows.every((t, at) => t === here[at]);
    if (same && this.tabs.some((t) => t.id === activeBefore)) return null;
    const others = this.tabs.filter((t) => !theirs(t) && !rows.includes(t));
    this.tabs = inSections([...others.filter(isRow), ...rows, ...others.filter((t) => !isRow(t))]);
    if (upgraded) {
      this.#reportPins();
      this.#keepFrozen();
    }
    if (this.tabs.some((t) => t.id === this.active)) {
      this.#save();
      return null;
    }
    const shown = this.shown;
    if (shown.length === 0) return this.append(withWorkspace(ALL_PROJECTS, workspace));
    return this.select(shown[Math.min(Math.max(at, 0), shown.length - 1)].id);
  }

  /** Workspace `workspace`'s tabs as `syncRows` upgrades them: each of `homes` the tab that becomes its row (made one
   * here), and the tabs merged into a row or at New Tab taken out of the list. A merge into the active tab's row keeps
   * the window there: the row is shown */
  #upgradeTabs(workspace: string, homes: readonly string[]): Partial<Record<string, AppTab>> {
    const mine = this.tabs.filter((t) => !isRow(t) && tabWorkspace(t) === workspace);
    const rows: Partial<Record<string, AppTab>> = {};
    const gone: AppTab[] = mine.filter((t) => namesNewTab(t.address));
    for (const home of homes) {
      const theirs = mine.filter((t) => rowHomeOf(t.address) === home);
      if (theirs.length === 0) continue;
      const row = theirs.find((t) => t.id === this.active) ?? theirs[0];
      gone.push(...theirs.filter((t) => t !== row));
      if (theirs.some((t) => t.id === this.active)) this.active = row.id;
      delete row.pinned;
      delete row.frozen;
      row.home = home;
      rows[home] = row;
    }
    this.tabs = this.tabs.filter((t) => !gone.includes(t));
    return rows;
  }

  /** Row `home` of the workspace shown (ATM-904), if it has one */
  row(home: string): AppTab | undefined {
    return this.tabs.find((t) => t.home === home && tabWorkspace(t) === this.workspace);
  }

  /** Workspace `id`'s pinned tabs as another window has them (the app shares them, ATM-842): those here become the
   * same, in the same order. A pinned tab here at another address follows, unless it is the one shown here (what the
   * user is looking at doesn't move under them); a new one is added; one no longer pinned there is closed here, the
   * one shown here kept as an open tab */
  syncPins(id: string, addresses: string[]) {
    const here = this.tabs.filter((t) => t.pinned && tabWorkspace(t) === id);
    const unused = [...here];
    const take = (fits: (t: AppTab) => boolean) => {
      const at = unused.findIndex(fits);
      return at < 0 ? undefined : unused.splice(at, 1)[0];
    };
    // Each address: a pinned tab here at it, else one here not shown (taken to it), else a new one
    const kept: AppTab[] = addresses.map((address) => {
      const same = take((t) => t.address === address);
      if (same) return same;
      const other = take((t) => t.id !== this.active && !addresses.includes(t.address));
      if (other) {
        other.address = address;
        other.history = historyAt(address);
        return other;
      }
      return { id: `t${this.#next++}`, address, history: historyAt(address), pinned: true };
    });
    const gone = unused;
    const rows = this.tabs.filter(isRow);
    const others = this.tabs.filter((t) => !here.includes(t) && !isRow(t));
    const shownGone = gone.find((t) => t.id === this.active);
    if (shownGone) delete shownGone.pinned;
    // The pinned first, the workspace's in their shared order where its first ones were
    const pinnedOthers = others.filter((t) => t.pinned);
    this.tabs = [
      ...rows,
      ...pinnedOthers,
      ...kept,
      ...(shownGone ? [shownGone] : []),
      ...others.filter((t) => !t.pinned),
    ];
    this.#reported[id] = JSON.stringify(addresses);
    this.#save();
  }

  /** Tab `tab` is now shown: its workspace is the window's, and it is the one used last (the one shown before it, if
   * it became active another way, a start, used just before) */
  #show(tab: AppTab) {
    if (this.active && this.active !== tab.id && !this.#used.includes(this.active)) this.#use(this.active);
    this.#use(tab.id);
    this.active = tab.id;
    if (this.perWorkspace) this.workspace = tabWorkspace(tab);
  }

  /** Tab `id`, the one used last */
  #use(id: string) {
    this.#used = [...this.#used.filter((u) => u !== id), id].slice(-USED_LIMIT);
  }

  /** The active tab moved: a move to another workspace's page takes the window there; a pinned tab's move
   * is its workspace's to share; a frozen one's (its own controls, in place) is where it is kept frozen */
  #moved() {
    const tab = this.current;
    if (tab && this.perWorkspace) this.workspace = tabWorkspace(tab);
    if (tab?.pinned) this.#reportPins();
    if (tab?.frozen) this.#keepFrozen();
    this.#save();
  }

  /** Each workspace's pinned addresses now */
  #pins(): Pins {
    const pins: Pins = {};
    for (const t of this.tabs.filter((t) => t.pinned)) (pins[tabWorkspace(t)] ??= []).push(t.address);
    return pins;
  }

  /** Remember the pins as they are, without reporting them (they came from the app) */
  #rememberPins() {
    this.#reported = Object.fromEntries(Object.entries(this.#pins()).map(([w, a]) => [w, JSON.stringify(a)]));
  }

  /** Report each workspace whose pinned tabs changed since last reported (one with none left, as empty) */
  #reportPins() {
    const now = this.#pins();
    const workspaces = [...Object.keys(now), ...Object.keys(this.#reported)].filter(
      (w, i, all) => all.indexOf(w) === i,
    );
    for (const w of workspaces) {
      const addresses = now[w] ?? [];
      const text = JSON.stringify(addresses);
      if (this.#reported[w] === text) continue;
      this.#reported[w] = text;
      this.#onPins?.(w, addresses);
    }
  }

  #save() {
    try {
      this.#storage?.setItem(
        STORE,
        JSON.stringify({ tabs: this.tabs, active: this.active, workspace: this.workspace, closed: this.closed }),
      );
    } catch {
      // a full or blocked storage: the tabs last until the page goes
    }
  }
}

/** How many pinned tabs `pins` holds */
function pinsIn(pins: Pins | null): number {
  return Object.values(pins ?? {}).reduce((n, a) => n + a.length, 0);
}

/** The window's session storage, or null where there is none or site data is blocked: reading `sessionStorage` itself
 * throws then, and at module level that kept the page from loading (ATM-676, audit D5) */
export function sessionStore(): Storage | null {
  try {
    return typeof sessionStorage === 'undefined' ? null : sessionStorage;
  } catch {
    return null;
  }
}

/** The frozen tabs' addresses in the app's prefs (ATM-890) */
const frozenPrefs: FrozenStore = {
  get: () => getPref('frozenTabs', []).filter((a): a is string => typeof a === 'string'),
  set: (addresses) => setPref('frozenTabs', addresses),
};

/** The page each workspace showed last, in the app's prefs (ATM-1258), each a text */
const shownPrefs: ShownStore = {
  get: () =>
    Object.fromEntries(
      Object.entries(getPref('workspaceTabs', {})).filter((e): e is [string, string] => typeof e[1] === 'string'),
    ),
  set: (shown) => setPref('workspaceTabs', shown),
};

/** The window's tabs (the app's; the browser has none) */
export const appTabs = new AppTabs(sessionStore(), frozenPrefs, shownPrefs);
