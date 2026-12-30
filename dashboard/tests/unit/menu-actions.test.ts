import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { MenuAction } from '../../src/lib/api/menu';
import {
  COMPMD_URL,
  menuStateOf,
  pageActions,
  pageLink,
  runDrawnAction,
  runMenuAction,
  runSystemItem,
  workspaceAfter,
  type MenuTarget,
  type PageActions,
  type WindowActions,
} from '../../src/lib/menu-actions';
import { pluginInfo } from '../../src/lib/plugin-info';
import { PROJECT_TABS, type ViewId } from '../../src/lib/tabs';

const fakes = vi.hoisted(() => ({ inApp: false, address: '/projects/abc/kanban', did: [] as string[] }));
vi.mock('../../src/lib/api/http', () => ({
  get inApp() {
    return fakes.inApp;
  },
}));
vi.mock('../../src/lib/navigation', () => ({
  currentAddress: () => fakes.address,
  back: () => fakes.did.push('navigation back') > 0,
  forward: () => fakes.did.push('navigation forward') > 0,
}));
vi.mock('../../src/lib/api/shell', () => ({
  openUrl: async (url: string) => void fakes.did.push(`shell open ${url}`),
  reloadWindow: async (fallback: () => void) => {
    fakes.did.push('shell reload');
    fallback();
  },
}));

beforeEach(() => {
  fakes.inApp = false;
  fakes.did = [];
});
afterEach(() => void vi.unstubAllGlobals());

function target(onProject = true, withSidebar = true): MenuTarget & { did: string[] } {
  const did: string[] = [];
  return {
    did,
    onProject,
    tab: 'kanban' as ViewId,
    includeArchived: false,
    workspace: 'work',
    filtersOpen: false,
    sidebarOpen: true,
    withSidebar,
    toggleSidebar: () => did.push('sidebar'),
    zoomShell: false,
    openTabsOpen: false,
    crumbSources: {
      workspaces: [{ id: 'default', name: '' }],
      projects: [
        { id: 'abc', name: 'abc' },
        { id: 'def', name: 'def' },
      ],
    },
    openDialog: (id) => did.push(`dialog ${id}`),
    openSettings: (section) => did.push(`settings ${section ?? ''}`.trim()),
    openHelp: () => did.push('help'),
    openWhatsNew: () => did.push('whats new'),
    selectTab: (tab) => did.push(`tab ${tab}`),
    setIncludeArchived: (on) => did.push(`archived ${on}`),
    openProject: (id) => did.push(`project ${id}`),
    openWorkspace: (id) => did.push(`workspace ${id}`),
    workspaces: [{ id: 'default' }, { id: 'work' }, { id: 'home' }],
    openWorkspaces: () => did.push('workspaces'),
    updates: { checkAppUpdate: async (_now, force) => void did.push(`update ${force}`) },
  };
}

function page(): PageActions & { did: string[] } {
  const did: string[] = [];
  return {
    did,
    back: () => did.push('back'),
    forward: () => did.push('forward'),
    reload: () => did.push('reload'),
    open: (url) => did.push(`open ${url}`),
    copy: async (text) => void did.push(`copy ${text}`),
    focusSearch: () => did.push('search'),
  };
}

describe('the app’s menu on the page (T-512)', () => {
  it('does what the same control does', () => {
    const t = target();
    const p = page();
    const run = (action: MenuAction) => runMenuAction(action, t, p);
    run({ kind: 'about' });
    run({ kind: 'help' });
    run({ kind: 'connect_agents' });
    run({ kind: 'quick_add' });
    run({ kind: 'whats_new' });
    run({ kind: 'check_for_updates' });
    run({ kind: 'view', id: 'list' });
    run({ kind: 'view', id: 'inbox' });
    run({ kind: 'view', id: 'not-a-view' });
    run({ kind: 'toggle_archived' });
    run({ kind: 'overview' });
    run({ kind: 'project', id: 'abc' });
    run({ kind: 'workspace', id: 'home' });
    expect(t.did).toEqual([
      'settings about',
      'help',
      'dialog agents',
      'dialog quick-add',
      'whats new',
      'update true',
      'tab list',
      'tab inbox',
      'archived true',
      'project null',
      'project abc',
      'workspace home',
    ]);
    run({ kind: 'find' });
    run({ kind: 'reload' });
    run({ kind: 'back' });
    run({ kind: 'forward' });
    run({ kind: 'github' });
    run({ kind: 'compmd' });
    expect(p.did).toEqual([
      'search',
      'reload',
      'back',
      'forward',
      `open ${pluginInfo.repository}`,
      `open ${COMPMD_URL}`,
    ]);
  });

  it('moves to the next and previous workspace and opens the Workspaces screen', () => {
    const t = target();
    const p = page();
    for (const kind of ['next_workspace', 'previous_workspace', 'configure_workspaces'] as const)
      runMenuAction({ kind }, t, p);
    expect(t.did).toEqual(['workspace home', 'workspace default', 'workspaces']);
    const alone = { ...target(), workspaces: [{ id: 'work' }] };
    runMenuAction({ kind: 'next_workspace' }, alone, p);
    expect(alone.did).toEqual([]);
  });

  it.each([
    [['a', 'b', 'c'], 'a', 1, 'b'],
    [['a', 'b', 'c'], 'c', 1, 'a'],
    [['a', 'b', 'c'], 'a', -1, 'c'],
    [['a', 'b', 'c'], 'b', -1, 'a'],
    [['a', 'b', 'c'], 'x', 1, 'a'],
    [['a', 'b', 'c'], 'x', -1, 'c'],
    [['a', 'b'], 'a', 1, 'b'],
    [['a'], 'a', 1, null],
    [[], 'a', -1, null],
  ] as const)('after %j at %s, a step of %i is %s', (ids, current, step, next) => {
    expect(workspaceAfter(ids, current, step)).toBe(next);
  });

  it('opens Settings (ATM-964: a page), opens and closes the filters, and copies the page’s link', async () => {
    const t = target();
    const p = page();
    runMenuAction({ kind: 'settings' }, t, p);
    expect(t.did).toEqual(['settings']);
    runMenuAction({ kind: 'toggle_filters' }, t, p);
    expect(t.filtersOpen).toBe(true);
    runMenuAction({ kind: 'toggle_filters' }, t, p);
    expect(t.filtersOpen).toBe(false);
    runMenuAction({ kind: 'copy_link' }, t, p);
    await Promise.resolve();
    expect(p.did).toEqual(['copy atm://projects/abc/kanban']);
    expect(pageLink('/projects/abc/list?task=T-1')).toBe('atm://projects/abc/list?task=T-1');
  });

  it('a copy that fails is logged', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    const p = { ...page(), copy: () => Promise.reject(new Error('denied')) };
    runMenuAction({ kind: 'copy_link' }, target(), p);
    await Promise.resolve();
    await Promise.resolve();
    expect(logged).toHaveBeenCalledWith('Copying the link failed:', expect.any(Error));
    logged.mockRestore();
  });

  it('switches views only on a project’s page; without tabs their items do nothing; Show Sidebar toggles it', () => {
    const t = target(false);
    const p = page();
    for (const kind of ['close_tab', 'next_tab', 'quit'] as const) runMenuAction({ kind }, t, p);
    runMenuAction({ kind: 'view', id: 'kanban' }, t, p);
    expect([...t.did, ...p.did]).toEqual([]);
    runMenuAction({ kind: 'toggle_sidebar' }, t, p);
    expect(t.did).toEqual(['sidebar']);
  });

  it('project-focused, Show Sidebar does nothing and shows unchecked: there is no sidebar (ATM-804)', () => {
    const t = target(true, false);
    runMenuAction({ kind: 'toggle_sidebar' }, t, page());
    expect(t.did).toEqual([]);
    expect(menuStateOf(t, true, [], []).sidebar).toBe(false);
  });

  it('under the zoom shell, Show Sidebar opens and closes the menu of the open tabs, the sidebar left as it is (ATM-1423)', () => {
    const t = { ...target(), zoomShell: true };
    runMenuAction({ kind: 'toggle_sidebar' }, t, page());
    expect([t.openTabsOpen, t.did]).toEqual([true, []]);
    runMenuAction({ kind: 'toggle_sidebar' }, t, page());
    expect(t.openTabsOpen).toBe(false);
  });

  it('in the menus the page draws, Quit and New Window are the window’s, the system’s items the webview’s', () => {
    const did: string[] = [];
    const window: WindowActions = {
      openWindow: async (address) => void did.push(`open ${address}`),
      closeWindow: async () => void did.push('close'),
      minimize: async () => void did.push('minimize'),
      exec: (command) => void did.push(`exec ${command}`),
    };
    const t = target();
    runDrawnAction({ kind: 'quit' }, t, window, page());
    runDrawnAction({ kind: 'new_window' }, t, window, page());
    runDrawnAction({ kind: 'view', id: 'list' }, t, window, page());
    for (const item of ['copy', 'select_all', 'minimize', 'services'] as const) runSystemItem(item, window);
    expect(did).toEqual(['close', 'open /', 'exec copy', 'exec selectAll', 'minimize']);
    expect(t.did).toEqual(['tab list']);
  });

  function windowTabs(did: string[]) {
    return {
      open: () => {},
      duplicate: (address: string) => did.push(`duplicate ${address}`),
      select: () => {},
      selectNumber: () => {},
      close: () => did.push('close'),
      closeOpen: () => {},
      reopen: () => did.push('reopen'),
      step: (s: 1 | -1) => did.push(`step ${s}`),
      move: () => {},
      place: () => {},
      freeze: () => {},
      toWindow: () => did.push('window'),
    };
  }

  it('New Tab should open the New Tab page in a tab of its own, under the zoom shell the top zoom level (ATM-1453)', () => {
    const did: string[] = [];
    runMenuAction({ kind: 'new_tab' }, target(), page(), windowTabs(did));
    runMenuAction({ kind: 'new_tab' }, { ...target(), zoomShell: true }, page(), windowTabs(did));
    expect(did).toEqual(['duplicate /new', 'duplicate /workspaces']);
  });

  it('the menu state should say whether the zoom shell is on, for File’s New Tab (ATM-1453)', () => {
    expect(menuStateOf({ ...target(), zoomShell: true }, true, [], []).zoom_shell).toBe(true);
  });

  it('the tab items act on the window’s tabs (T-514)', () => {
    const did: string[] = [];
    const tabs = {
      open: () => {},
      duplicate: () => {},
      select: () => {},
      selectNumber: () => {},
      close: () => did.push('close'),
      closeOpen: () => {},
      reopen: () => did.push('reopen'),
      step: (s: 1 | -1) => did.push(`step ${s}`),
      move: () => {},
      place: () => {},
      freeze: () => {},
      toWindow: () => did.push('window'),
    };
    for (const kind of [
      'close_tab',
      'reopen_closed_tab',
      'next_tab',
      'previous_tab',
      'move_tab_to_new_window',
    ] as const)
      runMenuAction({ kind }, target(), page(), tabs);
    expect(did).toEqual(['close', 'reopen', 'step 1', 'step -1', 'window']);
  });

  it('reports what the menu shows checked, and the keys the user changed (ATM-1324)', () => {
    const keys = [{ action: 'close_tab', platform: 'mac' as const, key: 'CmdOrCtrl+E' }];
    expect(menuStateOf(target(), true, ['kanban'], keys)).toEqual({
      view: 'kanban',
      sidebar: true,
      filters: false,
      archived: false,
      workspace: 'work',
      workspaces: true,
      zoom_shell: false,
      tabs: expect.any(Array),
      keys,
    });
    expect(menuStateOf(target(false), true, [], []).view).toBeNull();
    expect(menuStateOf(target(), false, [], []).workspaces).toBe(false);
    expect(menuStateOf(target(), true, [], []).keys).toEqual([]);
  });

  it('the View menu’s tabs: the bar’s first in its order, numbered; then every other view, unnumbered (ATM-1320)', () => {
    const tabs = menuStateOf(target(), true, ['inbox', 'kanban', 'not-a-view', 'graph'], []).tabs;
    expect(tabs.slice(0, 3)).toEqual([
      { tab: 'inbox', label: 'Inbox', number: 1 },
      { tab: 'kanban', label: 'Kanban', number: 2 },
      { tab: 'graph', label: 'Dependencies', number: 3 },
    ]);
    expect(tabs.slice(3).map((t) => [t.tab, t.number])).toEqual([
      ['list', null],
      ['project', null],
      ['reviews', null],
      ['documents', null],
      ['timeline', null],
      ['progress', null],
      ['agents', null],
    ]);
    const none = menuStateOf(target(), true, [], []).tabs;
    expect(none.map((t) => t.tab)).toEqual(PROJECT_TABS);
    expect(none.every((t) => t.number === null)).toBe(true);
    const all = menuStateOf(target(), true, [...PROJECT_TABS], []).tabs;
    expect(all.map((t) => t.number)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, null]);
  });
});

describe('what the page does itself', () => {
  it('back and forward go through the tab’s history (navigation)', () => {
    pageActions.back();
    pageActions.forward();
    expect(fakes.did).toEqual(['navigation back', 'navigation forward']);
  });

  it('reloads through the app in the app, the page itself in the browser', () => {
    const reload = vi.fn();
    vi.stubGlobal('location', { reload });
    pageActions.reload();
    expect(fakes.did).toEqual([]);
    expect(reload).toHaveBeenCalledTimes(1);
    fakes.inApp = true;
    pageActions.reload();
    expect(fakes.did).toEqual(['shell reload']);
    expect(reload).toHaveBeenCalledTimes(2);
  });

  it('opens a link in the user’s browser in the app, in a new tab with no opener in the browser', () => {
    const open = vi.fn();
    vi.stubGlobal('window', { open });
    pageActions.open('https://example.com/');
    expect(open).toHaveBeenCalledWith('https://example.com/', '_blank', 'noopener,noreferrer');
    fakes.inApp = true;
    pageActions.open('https://example.com/');
    expect(fakes.did).toEqual(['shell open https://example.com/']);
    expect(open).toHaveBeenCalledTimes(1);
  });

  it('copies to the clipboard, and focuses the search box when there is one', async () => {
    const writeText = vi.fn(async () => {});
    vi.stubGlobal('navigator', { clipboard: { writeText } });
    await pageActions.copy('atm://x');
    expect(writeText).toHaveBeenCalledWith('atm://x');
    const focus = vi.fn();
    const asked: string[] = [];
    vi.stubGlobal('document', {
      querySelector: (selector: string) => (asked.push(selector), asked.length === 1 ? { focus } : null),
    });
    pageActions.focusSearch();
    pageActions.focusSearch();
    expect(asked).toEqual(['#task-search', '#task-search']);
    expect(focus).toHaveBeenCalledTimes(1);
  });
});
