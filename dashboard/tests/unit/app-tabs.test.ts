import { describe, expect, it, vi } from 'vitest';
import { AppTabs, tabProject } from '../../src/lib/app-tabs.svelte';
import type { Layout } from '../../src/lib/appearance';
import {
  ALL_PROJECTS_ADDRESS,
  NEW_TAB_ADDRESS,
  newTabAddress,
  tabActions,
  type TabWindow,
} from '../../src/lib/tab-actions';

/** A storage in memory, as sessionStorage is the window's */
function memory(): Storage {
  const items = new Map<string, string>();
  return {
    get length() {
      return items.size;
    },
    clear: () => items.clear(),
    getItem: (k) => items.get(k) ?? null,
    key: (i) => [...items.keys()][i] ?? null,
    removeItem: (k) => void items.delete(k),
    setItem: (k, v) => void items.set(k, v),
  };
}

const addresses = (tabs: AppTabs) => tabs.tabs.map((t) => t.address);

describe('a tab’s own history (ATM-694)', () => {
  it('tabs an older page kept, without histories, start one at their address; a broken one too', () => {
    const storage = memory();
    storage.setItem(
      'atm-app-tabs',
      JSON.stringify({
        tabs: [
          { id: 't1', address: '/board' },
          { id: 't2', address: '/projects/p1', history: { entries: [], at: 3 } },
        ],
        active: 't1',
      }),
    );
    const tabs = new AppTabs(storage);
    tabs.start('/board');
    expect(tabs.tabs.map((t) => t.history)).toEqual([
      { entries: [{ address: '/board', state: {} }], at: 0 },
      { entries: [{ address: '/projects/p1', state: {} }], at: 0 },
    ]);
  });

  it('keeps its last 50 entries; Back and Forward stop at its ends; kept over a reload', () => {
    const storage = memory();
    const tabs = new AppTabs(storage);
    tabs.start('/');
    for (let i = 1; i <= 60; i++) tabs.push({ address: `/projects/p${i}`, state: {} });
    expect(tabs.current!.history.entries).toHaveLength(50);
    expect(tabs.current!.history.entries[0].address).toBe('/projects/p11');
    expect(tabs.go(1)).toBeNull();
    expect(tabs.go(-49)?.address).toBe('/projects/p11');
    expect([tabs.canGo(-1), tabs.go(-1), tabs.current!.address]).toEqual([false, null, '/projects/p11']);
    const reloaded = new AppTabs(storage);
    reloaded.start('/projects/p11');
    expect(reloaded.current!.history.at).toBe(0);
    expect(reloaded.canGo(1)).toBe(true);
  });
});

describe('site data blocked (ATM-676, audit D5)', () => {
  it('the module loads when reading sessionStorage throws; its tabs work, kept nowhere', async () => {
    const real = Object.getOwnPropertyDescriptor(globalThis, 'sessionStorage');
    Object.defineProperty(globalThis, 'sessionStorage', {
      configurable: true,
      get() {
        throw new DOMException('blocked', 'SecurityError');
      },
    });
    try {
      vi.resetModules();
      const module = await import('../../src/lib/app-tabs.svelte');
      expect(module.sessionStore()).toBeNull();
      module.appTabs.start('/projects/p1');
      expect(module.appTabs.tabs.map((t) => t.address)).toEqual(['/projects/p1']);
    } finally {
      Object.defineProperty(globalThis, 'sessionStorage', real!);
      vi.resetModules();
    }
  });
});

describe('the app’s tabs (T-514): a tab is an address', () => {
  it('starts with one tab at the page shown, and the active tab follows the page', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a/kanban');
    expect(addresses(tabs)).toEqual(['/projects/a/kanban']);
    tabs.follow('/projects/a/list?task=T-1');
    expect(tabs.current?.address).toBe('/projects/a/list?task=T-1');
  });

  it('opens a new tab after the active one, and steps round the ends', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    expect(tabs.open('/projects/b')).toBe('/projects/b');
    tabs.select(tabs.tabs[0].id);
    tabs.open('/projects/c');
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/c', '/projects/b']);
    expect(tabs.step(1)).toBe('/projects/b');
    expect(tabs.step(1)).toBe('/projects/a');
    expect(tabs.step(-1)).toBe('/projects/b');
    expect(tabs.select('nope')).toBeNull();
  });

  it('appends a tab at the end, whichever is active, and makes it active (ATM-785)', () => {
    const tabs = new AppTabs();
    tabs.start('/a');
    tabs.open('/b');
    tabs.open('/c');
    tabs.select(tabs.tabs[0].id);
    expect(tabs.append('/new')).toBe('/new');
    expect(addresses(tabs)).toEqual(['/a', '/b', '/c', '/new']);
    expect(tabs.current?.address).toBe('/new');
    // Its history starts there
    expect(tabs.canGo(-1)).toBe(false);
  });

  it('closing the active tab goes to the next (or the one before); closing the last one says so', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    tabs.open('/projects/b');
    tabs.open('/projects/c');
    tabs.select(tabs.tabs[1].id);
    expect(tabs.close(tabs.tabs[1].id)).toBe('/projects/c');
    expect(tabs.close(tabs.tabs[0].id)).toBeUndefined(); // not the active one: nothing to go to
    expect(addresses(tabs)).toEqual(['/projects/c']);
    expect(tabs.close('nope')).toBeUndefined();
    expect(tabs.close(tabs.tabs[0].id)).toBeNull();
  });

  it('moves a tab, and IDs are never reused', () => {
    const tabs = new AppTabs();
    tabs.start('/a');
    tabs.open('/b');
    tabs.open('/c');
    tabs.move(tabs.tabs[2].id, 0);
    expect(addresses(tabs)).toEqual(['/c', '/a', '/b']);
    tabs.move(tabs.tabs[0].id, 99);
    expect(addresses(tabs)).toEqual(['/a', '/b', '/c']);
    const ids = tabs.tabs.map((t) => t.id);
    tabs.close(tabs.active);
    tabs.open('/d');
    expect(ids).not.toContain(tabs.active);
  });

  it('keeps the tabs over a reload, at the page shown', () => {
    const storage = memory();
    const before = new AppTabs(storage);
    before.start('/projects/a');
    before.open('/projects/b');
    const after = new AppTabs(storage);
    after.start('/projects/b/list');
    expect(addresses(after)).toEqual(['/projects/a', '/projects/b/list']);
    after.open('/x');
    expect(new Set(after.tabs.map((t) => t.id)).size).toBe(3);
    // Something unreadable kept: a fresh start
    storage.setItem('atm-app-tabs', '{');
    const fresh = new AppTabs(storage);
    fresh.start('/');
    expect(addresses(fresh)).toEqual(['/']);
  });

  it('comes back with the tabs the app kept (T-518): the active one to go to; the app’s Reload too', () => {
    const storage = memory();
    const tabs = new AppTabs(storage);
    expect(tabs.start('/', { addresses: ['/projects/a', '/board'], active: 1 })).toBe('/board');
    expect(addresses(tabs)).toEqual(['/projects/a', '/board']);
    expect(tabs.kept).toEqual({
      addresses: ['/projects/a', '/board'],
      active: 1,
      pinned: 0,
      workspace: 'default',
      active_pinned: null,
    });
    tabs.select(tabs.tabs[0].id);
    expect(tabs.kept.active).toBe(0);
    // The page reloaded by itself (the app says nothing): its own tabs, the active one where the page is
    const reloaded = new AppTabs(storage);
    expect(reloaded.start('/projects/a/list', null)).toBeNull();
    expect(addresses(reloaded)).toEqual(['/projects/a/list', '/board']);
    // The app's Reload (ATM-584) loads the page at the app's root and says what the window showed: those, to go to
    const viaApp = new AppTabs(storage);
    expect(viaApp.start('/', { addresses: ['/projects/a/list', '/board'], active: 1 })).toBe('/board');
    expect(addresses(viaApp)).toEqual(['/projects/a/list', '/board']);
    // Nothing kept, or an active place out of range
    expect(new AppTabs().start('/', null)).toBeNull();
    const out = new AppTabs();
    expect(out.start('/', { addresses: ['/a', '/b'], active: 9 })).toBe('/a');
  });

  it('names a tab’s project from its address', () => {
    expect(tabProject('/projects/abc/list?task=T-1')).toBe('abc');
    expect(tabProject('/w/work/projects/abc')).toBe('abc');
    expect(tabProject('/')).toBeNull();
  });
});

describe('pinned tabs (ATM-807)', () => {
  const pins = (tabs: AppTabs) => tabs.tabs.map((t) => `${t.address}${t.pinned ? '*' : ''}`);
  function four() {
    const tabs = new AppTabs();
    tabs.start('/a');
    for (const a of ['/b', '/c', '/d']) tabs.open(a);
    return tabs;
  }

  it('pinning puts a tab at the end of the pinned ones, first in the list; unpinning, first among the open', () => {
    const tabs = four();
    tabs.place(tabs.tabs[2].id, true);
    tabs.place(tabs.tabs[3].id, true);
    expect(pins(tabs)).toEqual(['/c*', '/d*', '/a', '/b']);
    expect(tabs.pinnedCount).toBe(2);
    tabs.place(tabs.tabs[0].id, false);
    expect(pins(tabs)).toEqual(['/d*', '/c', '/a', '/b']);
  });

  it('a place in its section: within it, or into the other, kept within bounds', () => {
    const tabs = four();
    tabs.place(tabs.tabs[3].id, false, 0);
    expect(pins(tabs)).toEqual(['/d', '/a', '/b', '/c']);
    tabs.place(tabs.tabs[2].id, true, 5);
    expect(pins(tabs)).toEqual(['/b*', '/d', '/a', '/c']);
    tabs.place(tabs.tabs[3].id, true, 0);
    expect(pins(tabs)).toEqual(['/c*', '/b*', '/d', '/a']);
    tabs.place(tabs.tabs[2].id, false, 99);
    expect(pins(tabs)).toEqual(['/c*', '/b*', '/a', '/d']);
    tabs.place('nope', true);
    expect(pins(tabs)).toEqual(['/c*', '/b*', '/a', '/d']);
  });

  it('a drag along the strip keeps a tab in its section', () => {
    const tabs = four();
    tabs.place(tabs.tabs[0].id, true);
    tabs.move(tabs.tabs[0].id, 3);
    expect(pins(tabs)).toEqual(['/a*', '/b', '/c', '/d']);
    tabs.move(tabs.tabs[3].id, 0);
    expect(pins(tabs)).toEqual(['/a*', '/d', '/b', '/c']);
  });

  it('a tab opened from a pinned one is the first open tab, never pinned; + appends', () => {
    const tabs = four();
    tabs.place(tabs.tabs[0].id, true);
    tabs.place(tabs.tabs[1].id, true);
    tabs.select(tabs.tabs[0].id);
    tabs.open('/e');
    tabs.select(tabs.tabs[0].id);
    tabs.append('/f');
    expect(pins(tabs)).toEqual(['/a*', '/b*', '/e', '/c', '/d', '/f']);
  });

  it('the app keeps the open tabs, the pinned ones apart (ATM-842); an older file’s come back pinned (ATM-808)', () => {
    const tabs = four();
    tabs.place(tabs.tabs[2].id, true);
    // The pinned are the workspace's, which the app shares: the window keeps its open ones
    expect(tabs.kept).toEqual({
      addresses: ['/a', '/b', '/d'],
      active: 2,
      pinned: 0,
      workspace: 'default',
      active_pinned: null,
    });
    // A pinned tab active: its place among its workspace's pinned
    tabs.select(tabs.tabs[0].id);
    expect(tabs.kept.active_pinned).toBe(0);
    const back = new AppTabs();
    expect(back.start('/', { addresses: ['/c', '/a', '/b'], active: 0, pinned: 2 })).toBe('/c');
    expect(pins(back)).toEqual(['/c*', '/a*', '/b']);
    // From an app that kept none
    const old = new AppTabs();
    old.start('/', { addresses: ['/c', '/a'], active: 1 });
    expect(pins(old)).toEqual(['/c', '/a']);
    expect(old.kept.pinned).toBe(0);
  });

  it('kept over a reload with their pins; a list mixing them comes back pinned first', () => {
    const storage = new Map<string, string>();
    const store = {
      getItem: (k: string) => storage.get(k) ?? null,
      setItem: (k: string, v: string) => void storage.set(k, v),
    } as unknown as Storage;
    const tabs = new AppTabs(store);
    tabs.start('/a');
    tabs.open('/b');
    tabs.place(tabs.tabs[1].id, true);
    const again = new AppTabs(store);
    // The page comes back where its active tab was
    again.start('/b');
    expect(pins(again)).toEqual(['/b*', '/a']);
    storage.set(
      'atm-app-tabs',
      JSON.stringify({
        tabs: [
          { id: 't1', address: '/x' },
          { id: 't2', address: '/y', pinned: true },
        ],
        active: 't1',
      }),
    );
    const mixed = new AppTabs(store);
    mixed.start('/x');
    expect(pins(mixed)).toEqual(['/y*', '/x']);
  });
});

describe('tabs per workspace (ATM-842)', () => {
  const shown = (tabs: AppTabs) => tabs.shown.map((t) => `${t.address}${t.pinned ? '*' : ''}`);
  /** A window, tab-focused, with tabs in default and work; `pins` as the app shares them */
  function window_(pins: Record<string, string[]> = {}) {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.tabFocused = true;
    tabs.start('/board', null, pins);
    tabs.open('/projects/a');
    return tabs;
  }

  it('shows the workspace’s tabs; switching shows the other’s as it left them, closing nothing', () => {
    const tabs = window_();
    expect(tabs.switchTo('work')).toBe('/w/work/new');
    expect(shown(tabs)).toEqual(['/w/work/new']);
    tabs.open('/w/work/board');
    // Back: the tab it showed there last
    expect(tabs.switchTo('default')).toBe('/projects/a');
    expect(shown(tabs)).toEqual(['/board', '/projects/a']);
    expect(tabs.switchTo('work')).toBe('/w/work/board');
    expect(tabs.tabs).toHaveLength(4);
    expect(tabs.switchTo('work')).toBeNull();
    // Project-focused, the same, a workspace with no tabs starting at All projects' Overview (CR-255)
    tabs.tabFocused = false;
    expect(tabs.switchTo('lab')).toBe('/w/lab/projects');
    expect(shown(tabs)).toEqual(['/w/lab/projects']);
    expect(tabs.switchTo('default')).toBe('/projects/a');
    expect(shown(tabs)).toEqual(['/board', '/projects/a']);
    // Without tabs per workspace: every tab
    tabs.perWorkspace = false;
    expect(tabs.shown).toHaveLength(5);
  });

  it('a drag along the strip moves a tab among those shown, the other workspaces’ in place', () => {
    const tabs = window_();
    tabs.switchTo('work');
    tabs.open('/w/work/board');
    tabs.open('/w/work/list');
    tabs.switchTo('default');
    // default's: /board, /projects/a; work's in between in the list
    const [board] = tabs.shown;
    tabs.moveShown(board.id, 1);
    expect(shown(tabs)).toEqual(['/projects/a', '/board']);
    tabs.moveShown(board.id, 0);
    expect(shown(tabs)).toEqual(['/board', '/projects/a']);
    tabs.switchTo('work');
    expect(shown(tabs)).toEqual(['/w/work/new', '/w/work/board', '/w/work/list']);
  });

  it('a new tab, a step and a close stay within the workspace; its last tab closed opens New Tab there', () => {
    const tabs = window_();
    tabs.switchTo('work');
    // + appends in the workspace shown
    expect(tabs.append('/new')).toBe('/w/work/new');
    expect(tabs.step(1)).toBe('/w/work/new');
    expect(tabs.workspace).toBe('work');
    for (const t of [...tabs.shown]) tabs.close(t.id);
    expect(shown(tabs)).toEqual(['/w/work/new']);
    expect(tabs.workspace).toBe('work');
    // A link to another workspace's page takes the window there
    tabs.push({ address: '/w/lab/board', state: {} });
    expect(tabs.workspace).toBe('lab');
  });

  it('pinned tabs are reported per workspace when they change; another window’s come in, the one shown kept', () => {
    const told: [string, string[]][] = [];
    const tabs = window_({ default: ['/timeline'] });
    tabs.onPins((w, a) => told.push([w, a]));
    expect(shown(tabs)).toEqual(['/timeline*', '/board', '/projects/a']);
    tabs.place(tabs.shown[1].id, true);
    expect(told).toEqual([['default', ['/timeline', '/board']]]);
    // A pinned tab's page moves: told
    tabs.select(tabs.shown[1].id);
    tabs.push({ address: '/board?x=1', state: {} });
    expect(told.at(-1)).toEqual(['default', ['/timeline', '/board?x=1']]);
    const reports = told.length;
    // Another window's change: taken, not told back; the tab shown here stays where it is (as an open tab when no
    // longer pinned), a new pin added
    tabs.syncPins('default', ['/inbox', '/timeline']);
    expect(told).toHaveLength(reports);
    expect(shown(tabs)).toEqual(['/inbox*', '/timeline*', '/board?x=1', '/projects/a']);
    expect(tabs.current?.address).toBe('/board?x=1');
    // Unpinned here: told, with the workspace emptied of it
    tabs.place(tabs.shown[0].id, false);
    tabs.place(tabs.shown[0].id, false);
    expect(told.at(-1)).toEqual(['default', []]);
  });

  it('starts with the app’s pins, the window’s open tabs and its workspace; with none, New Tab there', () => {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    const back = tabs.start(
      '/',
      { addresses: ['/w/work/board'], active: 0, workspace: 'work', active_pinned: 1 },
      { default: ['/timeline'], work: ['/w/work/list', '/w/work/inbox'] },
    );
    expect(back).toBe('/w/work/inbox');
    expect(shown(tabs)).toEqual(['/w/work/list*', '/w/work/inbox*', '/w/work/board']);
    // No open tab after a quit, none pinned in its workspace: New Tab in it
    const empty = new AppTabs();
    empty.perWorkspace = true;
    empty.tabFocused = true;
    expect(empty.start('/', { addresses: [], active: 0, workspace: 'lab' }, { default: ['/timeline'] })).toBe(
      '/w/lab/new',
    );
  });

  it('project-focused, tabs at New Tab go to All projects’ Overview in their workspace; tab-focused they stay', () => {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.tabFocused = true;
    tabs.start('/', { addresses: ['/new', '/board', '/w/work/new'], active: 0, workspace: 'default' }, null);
    expect(tabs.leaveNewTabs()).toBeNull();
    expect(addresses(tabs)).toEqual(['/new', '/board', '/w/work/new']);
    tabs.tabFocused = false;
    // The active one moved: its address, to go to, its history's entry too (Back doesn't return to New Tab)
    expect(tabs.leaveNewTabs()).toBe('/projects');
    expect(addresses(tabs)).toEqual(['/projects', '/board', '/w/work/projects']);
    expect(tabs.entry()?.address).toBe('/projects');
    // Nothing at New Tab, or the active one elsewhere: nothing to go to
    expect(tabs.leaveNewTabs()).toBeNull();
    tabs.select(tabs.tabs[1].id);
    tabs.push({ address: '/new', state: {} });
    tabs.select(tabs.tabs[0].id);
    expect(tabs.leaveNewTabs()).toBeNull();
    expect(addresses(tabs)[1]).toBe('/projects');
  });

  it('a place in the sidebar’s section counts the workspace’s tabs only', () => {
    const tabs = window_();
    tabs.switchTo('work');
    tabs.open('/w/work/board');
    tabs.open('/w/work/list');
    // Pin work's second shown tab at the start of work's Pinned: default's tabs don't count
    tabs.place(tabs.shown[2].id, true, 0);
    tabs.place(tabs.shown[2].id, true, 0);
    expect(shown(tabs)).toEqual(['/w/work/board*', '/w/work/list*', '/w/work/new']);
    expect(tabs.tabs.filter((t) => t.pinned)).toHaveLength(2);
  });
});

// ATM-890 (inbox IN-29): frozen tabs, kept with the tab, and across restarts by their addresses
describe('frozen tabs (ATM-890)', () => {
  function store(start: string[] = []) {
    let kept = start;
    return { get: () => kept, set: (a: string[]) => void (kept = a), kept: () => kept };
  }

  it('freezes and unfreezes a tab; its addresses kept; kept over a reload with the tab', () => {
    const storage = memory();
    const frozen = store();
    const tabs = new AppTabs(storage, frozen);
    tabs.start('/projects/a/kanban');
    tabs.open('/projects/b');
    const board = tabs.tabs[0].id;
    tabs.freeze(board, true);
    expect(tabs.tabs[0].frozen).toBe(true);
    expect(frozen.kept()).toEqual(['/projects/a/kanban']);
    // Again: nothing changes; an unknown tab: nothing
    tabs.freeze(board, true);
    tabs.freeze('t99', true);
    expect(frozen.kept()).toEqual(['/projects/a/kanban']);
    const reloaded = new AppTabs(storage, store());
    reloaded.start('/projects/b');
    expect(reloaded.tabs[0].frozen).toBe(true);
    tabs.freeze(board, false);
    expect(tabs.tabs[0].frozen).toBeUndefined();
    expect(frozen.kept()).toEqual([]);
  });

  it('a frozen tab changed in place (a filter) is kept at its new address; closed, it is forgotten; reopened, kept again', () => {
    const frozen = store();
    const tabs = new AppTabs(null, frozen);
    tabs.start('/projects/a/kanban');
    tabs.open('/projects/b');
    tabs.select(tabs.tabs[0].id);
    tabs.freeze(tabs.active, true);
    tabs.replace({ address: '/projects/a/kanban?sprint=Next', state: {} });
    expect(frozen.kept()).toEqual(['/projects/a/kanban?sprint=Next']);
    tabs.close(tabs.active);
    expect(frozen.kept()).toEqual([]);
    tabs.reopen();
    expect(tabs.current!.frozen).toBe(true);
    expect(frozen.kept()).toEqual(['/projects/a/kanban?sprint=Next']);
  });

  it('tabs the app brings back at a frozen address are frozen again (a restart)', () => {
    const tabs = new AppTabs(null, store(['/projects/a/kanban']));
    tabs.start('/projects/a/kanban', { addresses: ['/projects/a/kanban', '/projects/b'], active: 0 });
    expect(tabs.tabs.map((t) => !!t.frozen)).toEqual([true, false]);
    // Nothing kept: none frozen
    const plain = new AppTabs(null, store());
    plain.start('/a', { addresses: ['/a'], active: 0 });
    expect(plain.tabs[0].frozen).toBeUndefined();
  });

  it('the action freezes the tab named', () => {
    const tabs = new AppTabs(null, store());
    tabs.start('/projects/a');
    const actions = tabActions(tabs, { go: vi.fn(), closeWindow: vi.fn(), openWindow: vi.fn(async () => true) });
    actions.freeze(tabs.active, true);
    expect(tabs.current!.frozen).toBe(true);
  });
});

// ATM-889 (inbox IN-28): Reopen Closed Tab, as Chrome's ⇧⌘T
describe('reopening a closed tab (ATM-889)', () => {
  it('reopens the last closed first, where it was, with its own history, and shows it; then the one before', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    tabs.open('/projects/b');
    tabs.push({ address: '/projects/b/list', state: {} });
    tabs.open('/projects/c');
    expect(tabs.canReopen).toBe(false);
    expect(tabs.reopen()).toBeUndefined();
    const b = tabs.tabs[1].id;
    tabs.close(b);
    tabs.close(tabs.tabs.find((t) => t.address === '/projects/c')!.id);
    expect(addresses(tabs)).toEqual(['/projects/a']);
    expect(tabs.canReopen).toBe(true);
    // c first, at the end (the tab it was before is gone); then b before it, with its history
    expect(tabs.reopen()).toBe('/projects/c');
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/c']);
    expect(tabs.reopen()).toBe('/projects/b/list');
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/b/list', '/projects/c']);
    expect(tabs.current!.history.entries.map((e) => e.address)).toEqual(['/projects/b', '/projects/b/list']);
    expect(tabs.canGo(-1)).toBe(true);
    // A new ID: never one used before in the window
    expect(tabs.current!.id).not.toBe(b);
    expect(tabs.canReopen).toBe(false);
  });

  it('a pinned tab comes back pinned, among the pinned; an open one among the open', () => {
    const tabs = new AppTabs();
    const reported: string[][] = [];
    tabs.onPins((_w, a) => reported.push(a));
    tabs.start('/projects/a');
    tabs.open('/projects/b');
    tabs.place(tabs.tabs[1].id, true);
    tabs.open('/projects/c');
    expect(addresses(tabs)).toEqual(['/projects/b', '/projects/c', '/projects/a']);
    tabs.close(tabs.tabs[0].id);
    expect(tabs.reopen()).toBe('/projects/b');
    expect(tabs.tabs.map((t) => `${t.address}${t.pinned ? '*' : ''}`)).toEqual([
      '/projects/b*',
      '/projects/c',
      '/projects/a',
    ]);
    // An open one: back among the open, before the tab it was before
    tabs.close(tabs.tabs.find((t) => t.address === '/projects/c')!.id);
    expect(tabs.reopen()).toBe('/projects/c');
    expect(tabs.tabs.map((t) => `${t.address}${t.pinned ? '*' : ''}`)).toEqual([
      '/projects/b*',
      '/projects/c',
      '/projects/a',
    ]);
    expect(reported.at(-1)).toEqual(['/projects/b']);
  });

  it('keeps each workspace’s last 25, and reopens the workspace shown’s own', () => {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.tabFocused = true;
    tabs.start('/board');
    for (let i = 1; i <= 30; i++) {
      tabs.open(`/projects/p${i}`);
      tabs.close(tabs.current!.id);
    }
    expect(tabs.closed).toHaveLength(25);
    expect(tabs.closed[0].tab.address).toBe('/projects/p6');
    tabs.switchTo('work');
    tabs.open('/w/work/list');
    tabs.close(tabs.current!.id);
    // Work's own first; then none left there, though default has some
    expect(tabs.reopen()).toBe('/w/work/list');
    expect(tabs.canReopen).toBe(false);
    tabs.switchTo('default');
    expect(tabs.reopen()).toBe('/projects/p30');
    expect(tabs.closed).toHaveLength(24);
  });

  it('kept over a reload of the page; not when the app starts the tabs again', () => {
    const storage = memory();
    const tabs = new AppTabs(storage);
    tabs.start('/projects/a');
    tabs.open('/projects/b');
    tabs.close(tabs.current!.id);
    const reloaded = new AppTabs(storage);
    reloaded.start('/projects/a');
    expect(reloaded.reopen()).toBe('/projects/b');
    // A new ID past every one kept, the closed ones' too
    expect(Number(reloaded.current!.id.slice(1))).toBeGreaterThan(2);
    const started = new AppTabs(storage);
    started.start('/projects/a', { addresses: ['/projects/a'], active: 0 });
    expect(started.canReopen).toBe(false);
    // Something unreadable kept: none to reopen
    storage.setItem(
      'atm-app-tabs',
      JSON.stringify({ tabs: [{ id: 't1', address: '/a' }], active: 't1', closed: [{ tab: null }, 7] }),
    );
    const odd = new AppTabs(storage);
    odd.start('/a');
    expect(odd.canReopen).toBe(false);
  });

  it('the action reopens and goes there; with nothing closed, nothing happens', () => {
    const went: string[] = [];
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    const actions = tabActions(tabs, {
      go: (address) => went.push(address),
      closeWindow: vi.fn(),
      openWindow: vi.fn(async () => true),
    });
    actions.reopen();
    expect(went).toEqual([]);
    actions.open('/projects/b');
    actions.close();
    actions.reopen();
    expect(went).toEqual(['/projects/b', '/projects/a', '/projects/b']);
  });
});

describe('what the tabs do (T-514)', () => {
  function setup() {
    const went: string[] = [];
    const win: TabWindow = {
      go: (address) => went.push(address),
      closeWindow: vi.fn(),
      openWindow: vi.fn(async () => true),
    };
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    return { tabs, actions: tabActions(tabs, win), win, went };
  }

  it('a new tab goes to the chooser of scope and item (ATM-755); select, step and close go where the tab is', () => {
    const { tabs, actions, went } = setup();
    actions.open();
    actions.open('/projects/b');
    actions.select(tabs.tabs[0].id);
    actions.step(1);
    actions.close();
    expect(went).toEqual(['/new', '/projects/b', '/projects/a', '/new', '/projects/b']);
  });

  it('a new tab (+, ⌘T) opens at the end of the strip; one from a link beside its opener (ATM-785)', () => {
    const { tabs, actions } = setup();
    actions.open('/projects/b');
    actions.open('/projects/c');
    actions.select(tabs.tabs[0].id);
    actions.open();
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/b', '/projects/c', '/new']);
    expect(tabs.current?.address).toBe('/new');
    actions.select(tabs.tabs[0].id);
    actions.open('/projects/d', true);
    actions.open('/projects/e');
    expect(addresses(tabs)).toEqual([
      '/projects/a',
      '/projects/e',
      '/projects/d',
      '/projects/b',
      '/projects/c',
      '/new',
    ]);
  });

  it('project-focused, a new tab opens on All projects’ Overview, at the end of the strip (ATM-804)', () => {
    const went: string[] = [];
    const layouts: Layout[] = ['project', 'tab'];
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    let layout: Layout = 'project';
    const actions = tabActions(tabs, {
      go: (address) => went.push(address),
      closeWindow: vi.fn(),
      openWindow: vi.fn(async () => true),
      layout: () => layout,
    });
    actions.open('/projects/b');
    actions.select(tabs.tabs[0].id);
    went.length = 0;
    for (const shown of layouts) {
      layout = shown;
      actions.open();
    }
    expect(went).toEqual([ALL_PROJECTS_ADDRESS, NEW_TAB_ADDRESS]);
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/b', '/projects', '/new']);
    expect([newTabAddress('project'), newTabAddress('tab')]).toEqual(['/projects', '/new']);
  });

  // ATM-892 (docs/tab-focused-layout-design.md §4): project-focused, roughly one tab per project
  describe('project-focused, a project that has a tab opens in it', () => {
    function focused(layout: Layout) {
      const went: string[] = [];
      const navigated: string[] = [];
      const tabs = new AppTabs();
      tabs.start('/projects/a/kanban');
      const actions = tabActions(tabs, {
        go: (address) => went.push(address),
        closeWindow: vi.fn(),
        openWindow: vi.fn(async () => true),
        layout: () => layout,
        navigate: (address) => navigated.push(address),
      });
      return { tabs, actions, went, navigated };
    }

    it('its own project: in place, in the tab shown, ⌘-click (background) or not', () => {
      const { tabs, actions, went, navigated } = focused('project');
      actions.open('/projects/a/kanban?task=ATM-1', true);
      actions.open('/projects/a/reviews/CR-2');
      expect(navigated).toEqual(['/projects/a/kanban?task=ATM-1', '/projects/a/reviews/CR-2']);
      expect(went).toEqual([]);
      expect(tabs.tabs).toHaveLength(1);
    });

    it('another project with a tab: a step in that tab’s history, in the background or brought forward', () => {
      const { tabs, actions, went, navigated } = focused('project');
      actions.open('/projects/b/kanban');
      const [a, b] = tabs.tabs.map((t) => t.id);
      actions.select(a);
      went.length = 0;
      // In the background: b moves, a stays shown
      actions.open('/projects/b/list?task=B-1', true);
      expect(tabs.active).toBe(a);
      expect(tabs.tabs.find((t) => t.id === b)?.history.entries.map((e) => e.address)).toEqual([
        '/projects/b/kanban',
        '/projects/b/list?task=B-1',
      ]);
      expect(went).toEqual([]);
      // Brought forward: b shown, at its new address
      actions.open('/projects/b/reviews/CR-3');
      expect(tabs.active).toBe(b);
      expect(went).toEqual(['/projects/b/reviews/CR-3']);
      expect(tabs.tabs).toHaveLength(2);
      expect(navigated).toEqual([]);
    });

    it('a project with no tab, All projects, or tab-focused: a new tab, as before', () => {
      const project = focused('project');
      project.actions.open('/projects/c/kanban');
      project.actions.open('/projects', true);
      project.actions.open('/projects');
      expect(addresses(project.tabs)).toEqual(['/projects/a/kanban', '/projects/c/kanban', '/projects', '/projects']);
      const tab = focused('tab');
      tab.actions.open('/projects/a/kanban?task=ATM-1', true);
      tab.actions.open('/projects/a/list');
      expect(addresses(tab.tabs)).toEqual(['/projects/a/kanban', '/projects/a/list', '/projects/a/kanban?task=ATM-1']);
      expect(tab.navigated).toEqual([]);
    });

    it('the tab it picks: the active one first among a project’s tabs, else the first; only among those shown', () => {
      const tabs = new AppTabs();
      tabs.start('/projects/a/kanban');
      tabs.open('/projects/a/list');
      const [first, second] = tabs.tabs.map((t) => t.id);
      expect(tabs.projectTab('/projects/a/inbox')?.id).toBe(second);
      tabs.open('/projects/b');
      expect(tabs.projectTab('/projects/a/inbox')?.id).toBe(first);
      expect(tabs.projectTab('/projects')).toBeUndefined();
      expect(tabs.projectTab('/projects/z')).toBeUndefined();
      tabs.perWorkspace = true;
      tabs.workspace = 'work';
      expect(tabs.projectTab('/projects/a/inbox')).toBeUndefined();
    });

    it('a visit to a gone tab does nothing; a pinned or frozen tab’s visit is kept as such', () => {
      let frozen: string[] = [];
      const tabs = new AppTabs(null, { get: () => frozen, set: (a) => (frozen = a) });
      const pins: string[][] = [];
      tabs.onPins((_, addresses) => pins.push(addresses));
      tabs.start('/projects/a/kanban');
      tabs.visit('gone', '/projects/x');
      expect(addresses(tabs)).toEqual(['/projects/a/kanban']);
      const id = tabs.tabs[0].id;
      tabs.place(id, true);
      tabs.freeze(id, true);
      tabs.open('/projects/b');
      tabs.visit(id, '/projects/a/list');
      expect(tabs.tabs[0]).toMatchObject({ pinned: true, frozen: true, address: '/projects/a/list' });
      expect(frozen).toEqual(['/projects/a/list']);
      expect(pins.at(-1)).toEqual(['/projects/a/list']);
    });
  });

  it('closing the last tab closes the window', () => {
    const { actions, win } = setup();
    actions.close();
    expect(win.closeWindow).toHaveBeenCalled();
  });

  it('Move Tab to New Window opens one at the tab’s address, and the tab leaves', async () => {
    const { tabs, actions, win, went } = setup();
    actions.open('/projects/b');
    actions.toWindow();
    await Promise.resolve();
    expect(win.openWindow).toHaveBeenCalledWith('/projects/b');
    expect(addresses(tabs)).toEqual(['/projects/a']);
    expect(went.at(-1)).toBe('/projects/a');
  });
});
