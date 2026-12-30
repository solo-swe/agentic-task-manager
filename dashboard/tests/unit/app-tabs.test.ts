import { describe, expect, it, vi } from 'vitest';
import { ALL_PROJECTS_ROW, AppTabs, rowAddress, rowHomeOf, tabProject } from '../../src/lib/app-tabs.svelte';

const prefs = vi.hoisted(() => ({ kept: {} as Record<string, unknown> }));
vi.mock('../../src/lib/prefs', () => ({
  getPref: (key: string, fallback: unknown) => (key in prefs.kept ? prefs.kept[key] : fallback),
  setPref: (key: string, value: unknown) => void (prefs.kept[key] = value),
}));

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

  it('the app’s tabs keep their frozen tabs’ addresses in the preferences; anything not an address left out', async () => {
    vi.resetModules();
    prefs.kept = { frozenTabs: ['/projects/a', 7] };
    const module = await import('../../src/lib/app-tabs.svelte');
    module.appTabs.start('/projects/a', { addresses: ['/projects/a', '/projects/b'], active: 0 });
    expect(module.appTabs.tabs.map((t) => !!t.frozen)).toEqual([true, false]);
    module.appTabs.freeze(module.appTabs.tabs[1].id, true);
    expect(prefs.kept.frozenTabs).toEqual(['/projects/a', '/projects/b']);
    vi.resetModules();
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
    expect(tabs.canGo(-1)).toBe(false);
  });

  it('closing the active tab goes to the next (or the one before); closing the last one says so', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    tabs.open('/projects/b');
    tabs.open('/projects/c');
    tabs.select(tabs.tabs[1].id);
    expect(tabs.close(tabs.tabs[1].id)).toBe('/projects/c');
    expect(tabs.close(tabs.tabs[0].id)).toBeUndefined();
    expect(addresses(tabs)).toEqual(['/projects/c']);
    expect(tabs.close('nope')).toBeUndefined();
    expect(tabs.close(tabs.tabs[0].id)).toBeNull();
  });

  describe('closing the active tab goes back to the one used before it', () => {
    const at = (tabs: AppTabs, address: string) => tabs.tabs.find((t) => t.address === address)!.id;
    const four = () => {
      const tabs = new AppTabs();
      tabs.start('/projects/a/kanban');
      for (const p of ['b', 'c', 'd']) tabs.open(`/projects/${p}/kanban`);
      tabs.select(at(tabs, '/projects/a/kanban'));
      return tabs;
    };

    it('the board a review was opened from, not the tab beside it', () => {
      const tabs = four();
      tabs.open('/projects/a/reviews/CR-7');
      expect(addresses(tabs)[1]).toBe('/projects/a/reviews/CR-7');
      expect(tabs.close(tabs.active)).toBe('/projects/a/kanban');
    });

    it('after switching around, the last used still open, Pinned or Open alike, each time', () => {
      const tabs = four();
      tabs.place(at(tabs, '/projects/d/kanban'), true);
      tabs.select(at(tabs, '/projects/d/kanban'));
      tabs.select(at(tabs, '/projects/b/kanban'));
      tabs.select(at(tabs, '/projects/c/kanban'));
      expect(tabs.close(tabs.active)).toBe('/projects/b/kanban');
      expect(tabs.close(tabs.active)).toBe('/projects/d/kanban');
      expect(tabs.close(tabs.active)).toBe('/projects/a/kanban');
    });

    it('closing another tab changes nothing, and it is never gone back to', () => {
      const tabs = four();
      tabs.select(at(tabs, '/projects/c/kanban'));
      tabs.select(at(tabs, '/projects/b/kanban'));
      expect(tabs.close(at(tabs, '/projects/c/kanban'))).toBeUndefined();
      expect(tabs.current?.address).toBe('/projects/b/kanban');
      expect(tabs.close(tabs.active)).toBe('/projects/a/kanban');
    });

    it('the one used before reopened is a new tab: the reopened one goes back to where it was reopened from', () => {
      const tabs = four();
      tabs.select(at(tabs, '/projects/c/kanban'));
      tabs.close(tabs.active);
      tabs.select(at(tabs, '/projects/b/kanban'));
      expect(tabs.reopen()).toBe('/projects/c/kanban');
      expect(tabs.close(tabs.active)).toBe('/projects/b/kanban');
    });

    it('none used yet: a neighbor, the next, else the one before; the last one closed says so', () => {
      const tabs = new AppTabs();
      tabs.start('/projects/a');
      tabs.open('/projects/b', true);
      tabs.open('/projects/c', true);
      expect(addresses(tabs)).toEqual(['/projects/a', '/projects/c', '/projects/b']);
      expect(tabs.close(tabs.active)).toBe('/projects/c');
      expect(tabs.close(tabs.active)).toBe('/projects/b');
      expect(tabs.close(tabs.active)).toBeNull();
    });

    it('not kept over a reload: the first close after one goes to a neighbor', () => {
      const storage = memory();
      const before = new AppTabs(storage);
      before.start('/projects/a/kanban');
      before.open('/projects/b/kanban');
      before.select(before.tabs[0].id);
      before.open('/projects/a/reviews/CR-7');
      const after = new AppTabs(storage);
      after.start('/projects/a/reviews/CR-7');
      expect(addresses(after)).toEqual(['/projects/a/kanban', '/projects/a/reviews/CR-7', '/projects/b/kanban']);
      expect(after.close(after.active)).toBe('/projects/b/kanban');
    });

    it('within the workspace shown: one used in another is never gone back to', () => {
      const tabs = new AppTabs();
      tabs.perWorkspace = true;
      tabs.start('/w/work/projects/a');
      tabs.open('/w/work/projects/b');
      tabs.switchTo('home');
      tabs.open('/w/home/projects/x');
      tabs.switchTo('work');
      expect(tabs.current?.address).toBe('/w/work/projects/b');
      expect(tabs.close(tabs.active)).toBe('/w/work/projects/a');
    });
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
    const reloaded = new AppTabs(storage);
    expect(reloaded.start('/projects/a/list', null)).toBeNull();
    expect(addresses(reloaded)).toEqual(['/projects/a/list', '/board']);
    const viaApp = new AppTabs(storage);
    expect(viaApp.start('/', { addresses: ['/projects/a/list', '/board'], active: 1 })).toBe('/board');
    expect(addresses(viaApp)).toEqual(['/projects/a/list', '/board']);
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

  it('pinning an address (the zoom shell’s pins, ATM-1416): a pinned tab after the pinned ones, in the background; the same address once', () => {
    const tabs = four();
    const told: string[][] = [];
    tabs.onPins((_, addresses) => told.push(addresses));
    tabs.place(tabs.tabs[0].id, true);
    const active = tabs.active;
    const id = tabs.pin('/projects/a/reviews/CR-1');
    expect(pins(tabs)).toEqual(['/a*', '/projects/a/reviews/CR-1*', '/b', '/c', '/d']);
    expect(tabs.active).toBe(active);
    expect(told.at(-1)).toEqual(['/a', '/projects/a/reviews/CR-1']);
    expect(tabs.pin('/projects/a/reviews/CR-1')).toBe(id);
    expect(tabs.pinnedCount).toBe(2);
    tabs.close(id);
    expect(pins(tabs)).toEqual(['/a*', '/b', '/c', '/d']);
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
    expect(tabs.kept).toEqual({
      addresses: ['/a', '/b', '/d'],
      active: 2,
      pinned: 0,
      workspace: 'default',
      active_pinned: null,
    });
    tabs.select(tabs.tabs[0].id);
    expect(tabs.kept.active_pinned).toBe(0);
    const back = new AppTabs();
    expect(back.start('/', { addresses: ['/c', '/a', '/b'], active: 0, pinned: 2 })).toBe('/c');
    expect(pins(back)).toEqual(['/c*', '/a*', '/b']);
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

describe('the tab showing an address', () => {
  it('the first in the sidebar’s order (the pinned before the open), the same page and what is over it', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a/list?task=ATM-1');
    tabs.open('/projects/b');
    tabs.open('/projects/a/list?task=ATM-1&q=x');
    const [first, , third] = tabs.tabs;
    expect(tabs.showing('/projects/a/list?task=ATM-1')?.id).toBe(first.id);
    tabs.place(third.id, true);
    expect(tabs.showing('/projects/a/list?task=ATM-1')?.id).toBe(third.id);
    expect(tabs.showing('/projects/a/list?task=ATM-2')).toBeUndefined();
    expect(tabs.showing('/projects/c')).toBeUndefined();
  });

  it('among the workspace shown’s tabs only', () => {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.start('/projects/a');
    tabs.switchTo('work');
    expect(tabs.showing('/projects/a')).toBeUndefined();
    tabs.switchTo('default');
    expect(tabs.showing('/projects/a')?.address).toBe('/projects/a');
  });
});

describe('tabs per workspace (ATM-842)', () => {
  const shown = (tabs: AppTabs) => tabs.shown.map((t) => `${t.address}${t.pinned ? '*' : ''}`);
  function window_(pins: Record<string, string[]> = {}) {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.start('/board', null, pins);
    tabs.open('/projects/a');
    return tabs;
  }

  it('shows the workspace’s tabs; switching shows the other’s as it left them, closing nothing', () => {
    const tabs = window_();
    expect(tabs.switchTo('work')).toBe('/w/work/projects');
    expect(shown(tabs)).toEqual(['/w/work/projects']);
    tabs.open('/w/work/board');
    expect(tabs.switchTo('default')).toBe('/projects/a');
    expect(shown(tabs)).toEqual(['/board', '/projects/a']);
    expect(tabs.switchTo('work')).toBe('/w/work/board');
    expect(tabs.tabs).toHaveLength(4);
    expect(tabs.switchTo('work')).toBeNull();
    expect(tabs.switchTo('lab')).toBe('/w/lab/projects');
    expect(shown(tabs)).toEqual(['/w/lab/projects']);
    expect(tabs.switchTo('default')).toBe('/projects/a');
    expect(shown(tabs)).toEqual(['/board', '/projects/a']);
    tabs.perWorkspace = false;
    expect(tabs.shown).toHaveLength(5);
  });

  it('a drag along the strip moves a tab among those shown, the other workspaces’ in place', () => {
    const tabs = window_();
    tabs.switchTo('work');
    tabs.open('/w/work/board');
    tabs.open('/w/work/list');
    tabs.switchTo('default');
    const [board] = tabs.shown;
    tabs.moveShown(board.id, 1);
    expect(shown(tabs)).toEqual(['/projects/a', '/board']);
    tabs.moveShown(board.id, 0);
    expect(shown(tabs)).toEqual(['/board', '/projects/a']);
    tabs.switchTo('work');
    expect(shown(tabs)).toEqual(['/w/work/projects', '/w/work/board', '/w/work/list']);
  });

  it('a new tab, a step and a close stay within the workspace; its last tab closed opens All Projects there', () => {
    const tabs = window_();
    tabs.switchTo('work');
    expect(tabs.append('/board')).toBe('/w/work/board');
    expect(tabs.step(1)).toBe('/w/work/projects');
    expect(tabs.workspace).toBe('work');
    for (const t of [...tabs.shown]) tabs.close(t.id);
    expect(shown(tabs)).toEqual(['/w/work/projects']);
    expect(tabs.workspace).toBe('work');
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
    tabs.select(tabs.shown[1].id);
    tabs.push({ address: '/board?x=1', state: {} });
    expect(told.at(-1)).toEqual(['default', ['/timeline', '/board?x=1']]);
    const reports = told.length;
    tabs.syncPins('default', ['/inbox', '/timeline']);
    expect(told).toHaveLength(reports);
    expect(shown(tabs)).toEqual(['/inbox*', '/timeline*', '/board?x=1', '/projects/a']);
    expect(tabs.current?.address).toBe('/board?x=1');
    tabs.place(tabs.shown[0].id, false);
    tabs.place(tabs.shown[0].id, false);
    expect(told.at(-1)).toEqual(['default', []]);
  });

  it('starts with the app’s pins, the window’s open tabs and its workspace; with none, All Projects there', () => {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    const back = tabs.start(
      '/',
      { addresses: ['/w/work/board'], active: 0, workspace: 'work', active_pinned: 1 },
      { default: ['/timeline'], work: ['/w/work/list', '/w/work/inbox'] },
    );
    expect(back).toBe('/w/work/inbox');
    expect(shown(tabs)).toEqual(['/w/work/list*', '/w/work/inbox*', '/w/work/board']);
    const empty = new AppTabs();
    empty.perWorkspace = true;
    expect(empty.start('/', { addresses: [], active: 0, workspace: 'lab' }, { default: ['/timeline'] })).toBe(
      '/w/lab/projects',
    );
  });

  it('a place in the sidebar’s section counts the workspace’s tabs only', () => {
    const tabs = window_();
    tabs.switchTo('work');
    tabs.open('/w/work/board');
    tabs.open('/w/work/list');
    tabs.place(tabs.shown[2].id, true, 0);
    tabs.place(tabs.shown[2].id, true, 0);
    expect(shown(tabs)).toEqual(['/w/work/board*', '/w/work/list*', '/w/work/projects']);
    expect(tabs.tabs.filter((t) => t.pinned)).toHaveLength(2);
  });
});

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
    const plain = new AppTabs(null, store());
    plain.start('/a', { addresses: ['/a'], active: 0 });
    expect(plain.tabs[0].frozen).toBeUndefined();
  });
});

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
    expect(tabs.reopen()).toBe('/projects/c');
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/c']);
    expect(tabs.reopen()).toBe('/projects/b/list');
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/b/list', '/projects/c']);
    expect(tabs.current!.history.entries.map((e) => e.address)).toEqual(['/projects/b', '/projects/b/list']);
    expect(tabs.canGo(-1)).toBe(true);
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
    expect(Number(reloaded.current!.id.slice(1))).toBeGreaterThan(2);
    const started = new AppTabs(storage);
    started.start('/projects/a', { addresses: ['/projects/a'], active: 0 });
    expect(started.canReopen).toBe(false);
    storage.setItem(
      'atm-app-tabs',
      JSON.stringify({ tabs: [{ id: 't1', address: '/a' }], active: 't1', closed: [{ tab: null }, 7] }),
    );
    const odd = new AppTabs(storage);
    odd.start('/a');
    expect(odd.canReopen).toBe(false);
  });
});

describe('the sidebar’s Clear (ATM-1267)', () => {
  function window_() {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.start('/x');
    tabs.open('/p');
    tabs.place(tabs.tabs[1].id, true);
    tabs.syncRows('default', ['a', ALL_PROJECTS_ROW]);
    tabs.open('/projects/a/list');
    tabs.open('/projects/b');
    return tabs;
  }
  const marked = (tabs: AppTabs) =>
    tabs.tabs.map((t) => `${t.address}${t.home !== undefined ? '#' : t.pinned ? '*' : ''}`);

  it('closes every open tab, the rows and pinned kept; the tab shown one of them, the first row is shown', () => {
    const tabs = window_();
    expect(tabs.openShown.map((t) => t.address)).toEqual(['/projects/a/list', '/projects/b', '/x']);
    expect(tabs.closeOpen()).toBe('/projects/a');
    expect(marked(tabs)).toEqual(['/projects/a#', '/projects#', '/p*']);
    expect(tabs.current?.address).toBe('/projects/a');
    expect(tabs.openShown).toEqual([]);
    expect(tabs.closeOpen()).toBeUndefined();
  });

  it('each goes onto the reopen list, which brings them back one at a time, in their places', () => {
    const tabs = window_();
    tabs.closeOpen();
    expect(tabs.reopen()).toBe('/x');
    expect(tabs.reopen()).toBe('/projects/b');
    expect(tabs.reopen()).toBe('/projects/a/list');
    expect(tabs.openShown.map((t) => t.address)).toEqual(['/projects/a/list', '/projects/b', '/x']);
    expect(tabs.canReopen).toBe(false);
  });

  it('a pinned tab or a row shown stays shown', () => {
    const tabs = window_();
    tabs.select(tabs.tabs.find((t) => t.pinned)!.id);
    expect(tabs.closeOpen()).toBeUndefined();
    expect(tabs.current?.address).toBe('/p');
  });
});

describe('Projects rows (ATM-904)', () => {
  const marked = (tabs: AppTabs) =>
    tabs.tabs.map((t) => `${t.address}${t.home !== undefined ? '#' : t.pinned ? '*' : ''}`);
  function window_(storage: Storage | null = null) {
    const tabs = new AppTabs(storage);
    tabs.perWorkspace = true;
    tabs.start('/x');
    tabs.open('/p');
    tabs.place(tabs.tabs[1].id, true);
    tabs.select(tabs.tabs.find((t) => t.address === '/p')!.id);
    tabs.syncRows('default', ['a', 'b', ALL_PROJECTS_ROW]);
    return tabs;
  }

  it('a row starts at its project with no tab named, or at All Projects; in another workspace, there', () => {
    expect(rowAddress('default', 'a')).toBe('/projects/a');
    expect(rowAddress('default', ALL_PROJECTS_ROW)).toBe('/projects');
    expect(rowAddress('work', 'a')).toBe('/w/work/projects/a');
    expect(rowAddress('work', ALL_PROJECTS_ROW)).toBe('/w/work/projects');
  });

  it('a row given its project’s own tab starts on it (ATM-1074); All Projects never takes one', () => {
    expect(rowAddress('default', 'a', 'inbox')).toBe('/projects/a/inbox');
    expect(rowAddress('work', 'a', 'list')).toBe('/w/work/projects/a/list');
    expect(rowAddress('default', ALL_PROJECTS_ROW, 'list')).toBe('/projects');
  });

  it('a new row starts on the tab its project was last on, or its first; a row already there keeps its own', () => {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.start('/x');
    const asked: string[] = [];
    const own = (home: string) => (asked.push(home), home === 'a' ? ('inbox' as const) : null);
    tabs.syncRows('default', ['a', 'b', ALL_PROJECTS_ROW], false, own);
    expect(tabs.row('a')?.address).toBe('/projects/a/inbox');
    expect(tabs.row('b')?.address).toBe('/projects/b');
    expect(tabs.row(ALL_PROJECTS_ROW)?.address).toBe('/projects');
    expect(asked).toEqual(['a', 'b']);
    tabs.syncRows('default', ['a', 'b', 'c', ALL_PROJECTS_ROW], false, () => 'graph');
    expect(tabs.row('a')?.address).toBe('/projects/a/inbox');
    expect(tabs.row('b')?.address).toBe('/projects/b');
    expect(tabs.row('c')?.address).toBe('/projects/c/graph');
  });

  it('the rows come first, in the order given, before the pinned and the open tabs; the tab shown stays', () => {
    const tabs = window_();
    expect(marked(tabs)).toEqual(['/projects/a#', '/projects/b#', '/projects#', '/p*', '/x']);
    expect(tabs.current?.address).toBe('/p');
    expect(tabs.rowCount).toBe(3);
    expect(tabs.pinnedCount).toBe(1);
    expect(tabs.row('b')?.address).toBe('/projects/b');
    expect(tabs.row('gone')).toBeUndefined();
  });

  it('the same rows again change nothing; reordered, each keeps its tab: where it is and its history', () => {
    const tabs = window_();
    const ids = tabs.tabs.map((t) => t.id);
    expect(tabs.syncRows('default', ['a', 'b', ALL_PROJECTS_ROW])).toBeNull();
    expect(tabs.tabs.map((t) => t.id)).toEqual(ids);
    tabs.select(tabs.row('a')!.id);
    tabs.push({ address: '/projects/a/list', state: {} });
    expect(tabs.syncRows('default', ['b', 'a', ALL_PROJECTS_ROW])).toBeNull();
    expect(marked(tabs)).toEqual(['/projects/b#', '/projects/a/list#', '/projects#', '/p*', '/x']);
    expect(tabs.row('a')?.id).toBe(ids[0]);
    expect(tabs.canGo(-1)).toBe(true);
  });

  it('a project added gets its row; one removed loses it, the tab shown staying when it was another', () => {
    const tabs = window_();
    expect(tabs.syncRows('default', ['a', 'b', 'c', ALL_PROJECTS_ROW])).toBeNull();
    expect(marked(tabs)).toEqual(['/projects/a#', '/projects/b#', '/projects/c#', '/projects#', '/p*', '/x']);
    expect(tabs.syncRows('default', ['a'])).toBeNull();
    expect(marked(tabs)).toEqual(['/projects/a#', '/p*', '/x']);
    expect(tabs.current?.address).toBe('/p');
  });

  it('the row shown removed: the tab in its place is shown, its address to go to', () => {
    const tabs = window_();
    tabs.select(tabs.row('b')!.id);
    expect(tabs.syncRows('default', ['a'])).toBe('/p');
    expect(tabs.current?.address).toBe('/p');
    const alone = new AppTabs();
    alone.perWorkspace = true;
    alone.start('/x');
    alone.syncRows('default', ['a']);
    alone.select(alone.row('a')!.id);
    alone.close(alone.tabs[1].id);
    expect(alone.syncRows('default', [])).toBe('/projects');
    expect(marked(alone)).toEqual(['/projects']);
  });

  it('a row is never closed, pinned, unpinned, frozen or dragged out of its place', () => {
    const tabs = window_();
    const row = tabs.row('a')!;
    const before = marked(tabs);
    expect(tabs.close(row.id)).toBeUndefined();
    tabs.place(row.id, true);
    tabs.place(row.id, false);
    tabs.freeze(row.id, true);
    tabs.move(row.id, 4);
    tabs.moveShown(row.id, 4);
    expect(marked(tabs)).toEqual(before);
    expect(row.frozen).toBeUndefined();
    tabs.move(tabs.tabs[4].id, 0);
    tabs.place(tabs.tabs[4].id, true, 0);
    expect(marked(tabs)).toEqual(['/projects/a#', '/projects/b#', '/projects#', '/x*', '/p*']);
  });

  it('a tab opened from a row is the first open one; a closed pinned tab reopens after the rows', () => {
    const tabs = window_();
    tabs.select(tabs.row('b')!.id);
    tabs.open('/e');
    expect(marked(tabs)).toEqual(['/projects/a#', '/projects/b#', '/projects#', '/p*', '/e', '/x']);
    tabs.close(tabs.tabs[3].id);
    tabs.reopen();
    expect(marked(tabs)).toEqual(['/projects/a#', '/projects/b#', '/projects#', '/p*', '/e', '/x']);
  });

  it('the app keeps neither the rows nor a row shown as a tab: the workspace’s projects are its rows', () => {
    const tabs = window_();
    expect(tabs.kept).toEqual({ addresses: ['/x'], active: 0, pinned: 0, workspace: 'default', active_pinned: 0 });
    tabs.select(tabs.row('a')!.id);
    expect(tabs.kept).toEqual({ addresses: ['/x'], active: 0, pinned: 0, workspace: 'default', active_pinned: null });
  });

  it('kept over a reload with the rest: the rows first again, each where it was', () => {
    const storage = memory();
    const tabs = window_(storage);
    tabs.select(tabs.row('a')!.id);
    tabs.push({ address: '/projects/a/list', state: {} });
    const again = new AppTabs(storage);
    again.perWorkspace = true;
    again.start('/projects/a/list');
    expect(marked(again)).toEqual(['/projects/a/list#', '/projects/b#', '/projects#', '/p*', '/x']);
    expect(again.current?.home).toBe('a');
  });

  it('the pins another window shares leave the rows first', () => {
    const tabs = window_();
    tabs.syncPins('default', ['/q', '/p']);
    expect(marked(tabs)).toEqual(['/projects/a#', '/projects/b#', '/projects#', '/q*', '/p*', '/x']);
  });

  it.each([
    ['/projects/a/kanban', 'a'],
    ['/projects/a/reviews', 'a'],
    ['/w/work/projects/a/list', 'a'],
    ['/projects', ALL_PROJECTS_ROW],
    ['/w/work/projects', ALL_PROJECTS_ROW],
    ['/projects/a/tasks/T-1', null],
    ['/projects/a/documents/docs/x.md', null],
    ['/projects/a/reviews/CR-1', null],
    ['/workspaces', null],
    ['/new', null],
  ])('the tab at %s becomes row %s', (address, home) => {
    expect(rowHomeOf(address)).toBe(home);
  });

  it('upgraded: a project’s tabs become its row, on the one shown, the others closed; New Tab closed; a page of its own stays', () => {
    let frozen: string[] = [];
    const tabs = new AppTabs(null, { get: () => frozen, set: (a) => (frozen = a) });
    tabs.perWorkspace = true;
    const pins: string[][] = [];
    tabs.onPins((_, addresses) => pins.push(addresses));
    tabs.start('/projects/a/kanban');
    tabs.open('/projects/a/list');
    tabs.open('/projects/b/inbox');
    const inbox = tabs.tabs.find((t) => t.address === '/projects/b/inbox')!.id;
    tabs.place(inbox, true);
    tabs.freeze(inbox, true);
    tabs.append('/new');
    tabs.append('/projects/a/reviews/CR-1');
    tabs.append('/projects');
    tabs.switchTo('work');
    tabs.push({ address: '/w/work/projects/c/list', state: {} });
    tabs.switchTo('default');
    tabs.select(tabs.tabs.find((t) => t.address === '/projects/a/list')!.id);
    expect(tabs.syncRows('default', ['a', 'b', ALL_PROJECTS_ROW], true)).toBeNull();
    expect(tabs.shown.map((t) => `${t.address}${t.home !== undefined ? '#' : ''}`)).toEqual([
      '/projects/a/list#',
      '/projects/b/inbox#',
      '/projects#',
      '/projects/a/reviews/CR-1',
    ]);
    expect(tabs.current?.home).toBe('a');
    expect(tabs.row('b')).not.toHaveProperty('pinned');
    expect(tabs.row('b')).not.toHaveProperty('frozen');
    expect(pins.at(-1)).toEqual([]);
    expect(frozen).toEqual([]);
    expect(tabs.tabs.find((t) => t.address === '/w/work/projects/c/list')?.home).toBeUndefined();
    expect(tabs.syncRows('work', ['c'], true)).toBeNull();
    expect(tabs.tabs.filter((t) => t.home === 'c').map((t) => t.address)).toEqual(['/w/work/projects/c/list']);
  });

  it('upgraded with the tab shown at New Tab: closed, the tab in its place shown; a project with no tab gets a new row', () => {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.start('/projects/a/kanban');
    tabs.append('/x');
    tabs.append('/new');
    expect(tabs.syncRows('default', ['a', 'b'], true)).toBe('/x');
    expect(marked(tabs)).toEqual(['/projects/a/kanban#', '/projects/b#', '/x']);
    const kept = new AppTabs();
    kept.perWorkspace = true;
    kept.start('/projects/a/kanban');
    kept.syncRows('default', ['a']);
    expect(marked(kept)).toEqual(['/projects/a#', '/projects/a/kanban']);
  });

  it('each workspace has its own rows: another’s change none here, and the window shows its own', () => {
    const tabs = window_();
    tabs.syncRows('work', ['c']);
    expect(tabs.shown.map((t) => t.address)).toEqual(['/projects/a', '/projects/b', '/projects', '/p', '/x']);
    expect(tabs.switchTo('work')).toBe('/w/work/projects/c');
    expect(tabs.current?.home).toBe('c');
    expect(tabs.row('a')).toBeUndefined();
    tabs.syncRows('default', ['a']);
    const rows = tabs.tabs.filter((t) => t.home !== undefined).map((t) => t.address);
    expect([...rows].sort()).toEqual(['/projects/a', '/w/work/projects/c']);
    expect(tabs.rowCount).toBe(2);
  });
});

describe('a workspace’s page after a reload or a restart (ATM-1258)', () => {
  function shownStore(kept: Record<string, string> = {}) {
    return { kept, get: () => ({ ...kept }), set: (shown: Record<string, string>) => void Object.assign(kept, shown) };
  }

  it('a switch keeps the page left; after a reload, switching back shows the tab at it, not All Projects', () => {
    const storage = memory();
    const store = shownStore();
    const tabs = new AppTabs(storage, null, store);
    tabs.perWorkspace = true;
    tabs.start('/projects/a');
    tabs.syncRows('default', ['a', 'b', ALL_PROJECTS_ROW]);
    tabs.select(tabs.row('a')!.id);
    tabs.push({ address: '/projects/a/graph', state: {} });
    tabs.switchTo('work');
    tabs.syncRows('work', ['c', ALL_PROJECTS_ROW]);
    expect(store.kept).toEqual({ default: '/projects/a/graph' });
    const reloaded = new AppTabs(storage, null, store);
    reloaded.perWorkspace = true;
    reloaded.start('/w/work/projects/c');
    expect(reloaded.switchTo('default')).toBe('/projects/a/graph');
    expect(reloaded.current?.home).toBe('a');
    expect(store.kept.work).toMatch(/^\/w\/work\/projects/);
  });

  it('after a restart, before its rows are in: the page left opened again as its row, which its rows keep', () => {
    const store = shownStore({ default: '/projects/b/list' });
    const tabs = new AppTabs(null, null, store);
    tabs.perWorkspace = true;
    tabs.start('/w/work/board', { addresses: ['/w/work/board', '/board'], active: 0, workspace: 'work' });
    expect(tabs.switchTo('default')).toBe('/projects/b/list');
    expect(tabs.current?.home).toBe('b');
    expect(tabs.syncRows('default', ['a', 'b', ALL_PROJECTS_ROW])).toBeNull();
    expect(tabs.current?.address).toBe('/projects/b/list');
    expect(tabs.shown.map((t) => t.home ?? t.address)).toEqual(['a', 'b', ALL_PROJECTS_ROW, '/board']);
  });

  it('a row moved to the page left; a page of its own opened again in a new tab; another workspace’s ignored', () => {
    const again = new AppTabs(null, null, shownStore({ default: '/projects/a/list' }));
    again.perWorkspace = true;
    again.start('/w/work/board');
    again.syncRows('default', ['a', ALL_PROJECTS_ROW]);
    expect(again.switchTo('default')).toBe('/projects/a/list');
    expect(again.current?.home).toBe('a');
    const own = new AppTabs(null, null, shownStore({ default: '/projects/a/reviews/CR-1' }));
    own.perWorkspace = true;
    own.start('/w/work/board');
    expect(own.switchTo('default')).toBe('/projects/a/reviews/CR-1');
    expect(own.current?.home).toBeUndefined();
    const elsewhere = new AppTabs(null, null, shownStore({ default: '/w/lab/board' }));
    elsewhere.perWorkspace = true;
    elsewhere.start('/w/work/board');
    expect(elsewhere.switchTo('default')).toBe('/projects');
  });
});

describe('the tab list’s changes (T-514)', () => {
  it('a tab appended goes at the end of the strip; one opened from a link beside its opener, in the background or shown (ATM-785)', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    expect(tabs.open('/projects/b')).toBe('/projects/b');
    tabs.select(tabs.tabs[0].id);
    expect(tabs.append('/new')).toBe('/new');
    expect(tabs.current?.address).toBe('/new');
    tabs.select(tabs.tabs[0].id);
    tabs.open('/projects/d', true);
    tabs.open('/projects/e');
    expect(addresses(tabs)).toEqual(['/projects/a', '/projects/e', '/projects/d', '/projects/b', '/new']);
    expect(tabs.current?.address).toBe('/projects/e');
  });

  describe('a tab’s visit (ATM-892)', () => {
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

  it('closing the last tab answers none: the window goes', () => {
    const tabs = new AppTabs();
    tabs.start('/projects/a');
    expect(tabs.close(tabs.active)).toBeNull();
  });
});

describe('the zoom shell’s strip (ATM-1447)', () => {
  function strip(...at: string[]): AppTabs {
    const tabs = new AppTabs();
    tabs.perWorkspace = true;
    tabs.strip = true;
    tabs.start(at[0]);
    for (const address of at.slice(1)) tabs.append(address);
    return tabs;
  }

  it('one strip should show every workspace’s tabs, and opening one keeps its own workspace', () => {
    const tabs = strip('/projects/a', '/w/home/projects/b');
    expect(tabs.byWorkspace).toBe(false);
    expect(tabs.shown.map((t) => t.address)).toEqual(['/projects/a', '/w/home/projects/b']);
    expect(tabs.append('/w/other/projects/c')).toBe('/w/other/projects/c');
  });

  it('a new tab should open after the one shown, whatever workspace it is in', () => {
    const tabs = strip('/projects/a', '/projects/b', '/projects/c');
    tabs.select(tabs.tabs[0].id);
    expect(tabs.open('/w/home/workspaces')).toBe('/w/home/workspaces');
    expect(addresses(tabs)).toEqual(['/projects/a', '/w/home/workspaces', '/projects/b', '/projects/c']);
  });

  it('closing the tab shown should show its right neighbor, else its left, never the one used last', () => {
    const tabs = strip('/projects/a', '/projects/b', '/projects/c', '/projects/d');
    tabs.select(tabs.tabs[3].id);
    tabs.select(tabs.tabs[1].id);
    expect(tabs.close(tabs.active)).toBe('/projects/c');
    expect(tabs.close(tabs.tabs[2].id)).toBeUndefined();
    tabs.select(tabs.tabs[1].id);
    expect(tabs.close(tabs.active)).toBe('/projects/a');
    expect(tabs.close(tabs.active)).toBeNull();
  });

  it('the reopen list should keep the last ten closed, every workspace’s, each with its history', () => {
    const tabs = strip('/projects/keep');
    for (let i = 1; i <= 12; i++) {
      tabs.append(i % 2 ? `/projects/p${i}` : `/w/home/projects/p${i}`);
      tabs.push({ address: `/projects/p${i}/list`, state: {} });
      tabs.close(tabs.active);
    }
    expect(tabs.closed).toHaveLength(10);
    expect(tabs.closed[0].tab.address).toBe('/projects/p3/list');
    expect(tabs.reopen()).toBe('/projects/p12/list');
    expect(tabs.current!.history.entries.map((e) => e.address)).toEqual(['/w/home/projects/p12', '/projects/p12/list']);
  });

  it('the projects’ rows should go, the one shown kept as a tab of its own after the pinned (ATM-1448)', () => {
    const tabs = strip('/projects/open');
    tabs.syncRows('default', ['a', 'b']);
    tabs.place(tabs.tabs.at(-1)!.id, true);
    const shownRow = tabs.tabs.find((t) => t.home === 'b')!;
    tabs.select(shownRow.id);
    tabs.unrow();
    expect(tabs.tabs.map((t) => [t.address, t.home ?? null, !!t.pinned])).toEqual([
      ['/projects/open', null, true],
      ['/projects/b', null, false],
    ]);
    expect(tabs.active).toBe(shownRow.id);
  });

  it('without rows, dropping them should change nothing', () => {
    const tabs = strip('/projects/a', '/projects/b');
    const before = JSON.stringify(tabs.tabs);
    tabs.unrow();
    expect(JSON.stringify(tabs.tabs)).toBe(before);
  });

  it('a pinned tab should stay first, moved among the pinned only, the others among the others', () => {
    const tabs = strip('/projects/a', '/projects/b', '/projects/c');
    tabs.place(tabs.tabs[2].id, true);
    expect(addresses(tabs)).toEqual(['/projects/c', '/projects/a', '/projects/b']);
    tabs.move(tabs.tabs[0].id, 2);
    expect(addresses(tabs)[0]).toBe('/projects/c');
    tabs.move(tabs.tabs[2].id, 0);
    expect(addresses(tabs)).toEqual(['/projects/c', '/projects/b', '/projects/a']);
  });

  it('every link should navigate in place on a strip, a frozen tab’s and a row’s too, and elsewhere only off it', () => {
    const tabs = strip('/projects/a/kanban');
    tabs.freeze(tabs.active, true);
    expect(tabs.opensElsewhere('/projects/a/kanban', '/projects/b/kanban', true)).toBe(false);
    tabs.strip = false;
    expect(tabs.opensElsewhere('/projects/a/kanban', '/projects/b/kanban', true)).toBe(true);
    expect(tabs.opensElsewhere('/projects/a/kanban', '/projects/b/kanban', false)).toBe(false);
    tabs.freeze(tabs.active, false);
    expect(tabs.opensElsewhere('/projects/a/kanban', '/projects/b/kanban', true)).toBe(false);
    tabs.syncRows('default', ['a']);
    tabs.select(tabs.row('a')!.id);
    expect(tabs.opensElsewhere('/projects/a/kanban', '/projects/b/kanban', false)).toBe(true);
    expect(tabs.opensElsewhere('/projects/a/kanban', '/projects/a/list', false)).toBe(false);
    tabs.strip = true;
    expect(tabs.opensElsewhere('/projects/a/kanban', '/projects/b/kanban', false)).toBe(false);
    expect(new AppTabs().opensElsewhere('/a', '/b', true)).toBe(false);
  });

  it('a row should close as any tab on a strip, and stay off it', () => {
    const tabs = strip('/projects/a');
    tabs.strip = false;
    tabs.syncRows('default', ['b']);
    const row = tabs.row('b')!.id;
    expect(tabs.close(row)).toBeUndefined();
    expect(tabs.tabs.some((t) => t.id === row)).toBe(true);
    tabs.strip = true;
    tabs.close(row);
    expect(tabs.tabs.some((t) => t.id === row)).toBe(false);
  });

  it('tab N should show the Nth tab, 9 the last, and nothing past the end', () => {
    const tabs = strip('/projects/a', '/projects/b', '/projects/c');
    expect(tabs.selectNumber(2)).toBe('/projects/b');
    expect(tabs.selectNumber(9)).toBe('/projects/c');
    expect(tabs.selectNumber(1)).toBe('/projects/a');
    expect(tabs.selectNumber(4)).toBeNull();
    expect(tabs.selectNumber(0)).toBeNull();
    expect(new AppTabs().selectNumber(9)).toBeNull();
  });
});
