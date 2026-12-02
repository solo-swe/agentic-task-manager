import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { listenForMenu, menuDefinition, reportMenuState, shortcutLabel, type MenuAction } from '../../src/lib/api/menu';
import {
  COMPMD_URL,
  menuStateOf,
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
import type { ViewId } from '../../src/lib/tabs';

/** A stand-in for the dashboard, recording what each action did */
function target(onProject = true, withSidebar = true): MenuTarget & { did: string[] } {
  const did: string[] = [];
  return {
    did,
    onProject,
    tab: 'kanban' as ViewId,
    includeArchived: false,
    workspace: 'work',
    settingsOpen: false,
    filtersOpen: false,
    sidebarOpen: true,
    withSidebar,
    toggleSidebar: () => did.push('sidebar'),
    openDialog: (id) => did.push(`dialog ${id}`),
    openWhatsNew: () => did.push('whats new'),
    selectTab: (tab) => did.push(`tab ${tab}`),
    setIncludeArchived: (on) => did.push(`archived ${on}`),
    openProject: (id) => did.push(`project ${id}`),
    openWorkspace: (id) => did.push(`workspace ${id}`),
    workspaces: [{ id: 'default' }, { id: 'work' }, { id: 'home' }],
    openWorkspaces: (at) => did.push(`workspaces ${at}`),
    checkAppUpdate: async (_now, force) => void did.push(`update ${force}`),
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
  afterEach(() => clearMocks());

  it('does what the same control does', () => {
    const t = target();
    const p = page();
    const run = (action: MenuAction) => runMenuAction(action, t, p);
    run({ kind: 'about' });
    run({ kind: 'help' });
    run({ kind: 'connect_agents' });
    run({ kind: 'whats_new' });
    run({ kind: 'check_for_updates' });
    run({ kind: 'show_list' });
    run({ kind: 'show_graph' });
    run({ kind: 'toggle_archived' });
    run({ kind: 'overview' });
    run({ kind: 'project', id: 'abc' });
    run({ kind: 'workspace', id: 'home' });
    expect(t.did).toEqual([
      'dialog about',
      'dialog help',
      'dialog agents',
      'whats new',
      'update true',
      'tab list',
      'tab graph',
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

  // ATM-846: the Workspaces menu moves through the workspaces in the user's order, around the ends, and opens the
  // Workspaces screen on a new workspace, on the one shown, or on adding a project to it
  it('moves to the next and previous workspace and opens the Workspaces screen', () => {
    const t = target();
    const p = page();
    for (const kind of [
      'next_workspace',
      'previous_workspace',
      'new_workspace',
      'configure_workspaces',
      'add_project_to_workspace',
    ] as const)
      runMenuAction({ kind }, t, p);
    expect(t.did).toEqual([
      'workspace home',
      'workspace default',
      'workspaces new',
      'workspaces configure',
      'workspaces add',
    ]);
    // One workspace alone: nowhere to move
    const alone = { ...target(), workspaces: [{ id: 'work' }] };
    runMenuAction({ kind: 'next_workspace' }, alone, p);
    expect(alone.did).toEqual([]);
  });

  it.each([
    [['a', 'b', 'c'], 'a', 1, 'b'],
    [['a', 'b', 'c'], 'c', 1, 'a'],
    [['a', 'b', 'c'], 'a', -1, 'c'],
    [['a', 'b', 'c'], 'b', -1, 'a'],
    // The one shown isn't listed (gone meanwhile): the first, or the last
    [['a', 'b', 'c'], 'x', 1, 'a'],
    [['a', 'b', 'c'], 'x', -1, 'c'],
    [['a', 'b'], 'a', 1, 'b'],
    [['a'], 'a', 1, null],
    [[], 'a', -1, null],
  ] as const)('after %j at %s, a step of %i is %s', (ids, current, step, next) => {
    expect(workspaceAfter(ids, current, step)).toBe(next);
  });

  it('opens and closes the popups, and copies the page’s link', async () => {
    const t = target();
    const p = page();
    runMenuAction({ kind: 'settings' }, t, p);
    runMenuAction({ kind: 'toggle_filters' }, t, p);
    expect([t.settingsOpen, t.filtersOpen]).toEqual([true, true]);
    runMenuAction({ kind: 'toggle_filters' }, t, p);
    expect(t.filtersOpen).toBe(false);
    runMenuAction({ kind: 'copy_link' }, t, p);
    await Promise.resolve();
    expect(p.did).toEqual([`copy ${pageLink()}`]);
    expect(pageLink('/projects/abc/list?task=T-1')).toBe('atm://projects/abc/list?task=T-1');
  });

  it('switches views only on a project’s page; without tabs their items do nothing; Show Sidebar toggles it', () => {
    const t = target(false);
    const p = page();
    for (const kind of ['show_kanban', 'new_tab', 'close_tab', 'next_tab', 'quit'] as const)
      runMenuAction({ kind }, t, p);
    expect([...t.did, ...p.did]).toEqual([]);
    runMenuAction({ kind: 'toggle_sidebar' }, t, p);
    expect(t.did).toEqual(['sidebar']);
  });

  it('project-focused, Show Sidebar does nothing and shows unchecked: there is no sidebar (ATM-804)', () => {
    const t = target(true, false);
    runMenuAction({ kind: 'toggle_sidebar' }, t, page());
    expect(t.did).toEqual([]);
    expect(menuStateOf(t).sidebar).toBe(false);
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
    runDrawnAction({ kind: 'show_list' }, t, window, page());
    for (const item of ['copy', 'select_all', 'minimize', 'services'] as const) runSystemItem(item, window);
    expect(did).toEqual(['close', 'open /', 'exec copy', 'exec selectAll', 'minimize']);
    expect(t.did).toEqual(['tab list']);
  });

  it('the tab items act on the window’s tabs (T-514)', () => {
    const did: string[] = [];
    const tabs = {
      open: () => did.push('open'),
      select: () => {},
      close: () => did.push('close'),
      step: (s: 1 | -1) => did.push(`step ${s}`),
      move: () => {},
      place: () => {},
      toWindow: () => did.push('window'),
    };
    for (const kind of ['new_tab', 'close_tab', 'next_tab', 'previous_tab', 'move_tab_to_new_window'] as const)
      runMenuAction({ kind }, target(), page(), tabs);
    expect(did).toEqual(['open', 'close', 'step 1', 'step -1', 'window']);
  });

  it('shows shortcuts as Windows and Linux write them', () => {
    expect(shortcutLabel('CmdOrCtrl+Digit3')).toBe('Ctrl+3');
    expect(shortcutLabel('Alt+CmdOrCtrl+Comma')).toBe('Alt+Ctrl+,');
    expect(shortcutLabel('Alt+ArrowLeft')).toBe('Alt+←');
    expect(shortcutLabel(null)).toBe('');
  });

  it('asks the app for its menus, none when it can’t say', async () => {
    mockIPC((command) => (command === 'menu' ? [{ label: 'View', windows: false, entries: [] }] : null));
    expect(await menuDefinition()).toEqual([{ label: 'View', windows: false, entries: [] }]);
    clearMocks();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no app');
    });
    expect(await menuDefinition()).toEqual([]);
    logged.mockRestore();
  });

  it('reports what the menu shows checked', () => {
    expect(menuStateOf(target())).toEqual({
      view: 'kanban',
      sidebar: true,
      filters: false,
      archived: false,
      workspace: 'work',
    });
    expect(menuStateOf(target(false)).view).toBeNull();
  });

  it('listens on a channel and reports the state through the app’s commands', async () => {
    const asked: [string, unknown][] = [];
    mockIPC((command, args) => {
      asked.push([command, command === 'menu_state' ? (args as { shown: unknown }).shown : null]);
    });
    await listenForMenu(() => {});
    const shown = menuStateOf(target());
    await reportMenuState(shown);
    expect(asked).toEqual([
      ['subscribe_menu', null],
      ['menu_state', shown],
    ]);

    clearMocks();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no app');
    });
    await reportMenuState(shown);
    expect(logged).toHaveBeenCalled();
    logged.mockRestore();
  });

  it('runs each action the channel brings, and nothing for a message that isn’t one', async () => {
    let channel = -1;
    mockIPC((command, args) => {
      if (command === 'subscribe_menu') channel = (args as { channel: { id: number } }).channel.id;
    });
    const ran: MenuAction[] = [];
    await listenForMenu((action) => ran.push(action));
    const internals = (window as unknown as { __TAURI_INTERNALS__: { runCallback: (id: number, m: unknown) => void } })
      .__TAURI_INTERNALS__;
    const messages = [{ kind: 'about' }, null, 'about', { kind: 3 }, {}, { kind: 'project', id: 'p1' }];
    messages.forEach((message, index) => internals.runCallback(channel, { index, message }));
    expect(ran).toEqual([{ kind: 'about' }, { kind: 'project', id: 'p1' }]);
  });

  it('shows every key the menus name as Windows and Linux write it', () => {
    expect(shortcutLabel('CmdOrCtrl+Slash')).toBe('Ctrl+/');
    expect(shortcutLabel('CmdOrCtrl+Shift+BracketLeft')).toBe('Ctrl+Shift+[');
    expect(shortcutLabel('CmdOrCtrl+Shift+BracketRight')).toBe('Ctrl+Shift+]');
    expect(shortcutLabel('Alt+ArrowRight')).toBe('Alt+→');
    expect(shortcutLabel('F5')).toBe('F5');
    expect(shortcutLabel('')).toBe('');
  });
});
