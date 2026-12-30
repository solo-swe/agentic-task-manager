import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  listenForMenu,
  menuDefinition,
  modifiersLabel,
  reportMenuState,
  shortcutLabel,
  type MenuAction,
  type MenuState,
} from '../../src/lib/api/menu';

const SHOWN: MenuState = {
  view: 'kanban',
  sidebar: true,
  filters: false,
  archived: false,
  workspace: 'work',
  workspaces: true,
  zoom_shell: false,
  tabs: [{ tab: 'kanban', label: 'Kanban', number: 1 }],
  keys: [{ action: 'close_tab', platform: 'others', key: 'Ctrl+E' }],
};

afterEach(() => clearMocks());

describe('the app’s menus', () => {
  it('shows shortcuts as Windows and Linux write them', () => {
    expect(shortcutLabel('CmdOrCtrl+Digit3')).toBe('Ctrl+3');
    expect(shortcutLabel('Alt+CmdOrCtrl+Comma')).toBe('Ctrl+Alt+,');
    expect(shortcutLabel('Alt+ArrowLeft')).toBe('Alt+←');
    expect(shortcutLabel('Shift+CmdOrCtrl+Digit2')).toBe('Ctrl+Shift+2');
    expect(shortcutLabel('Shift+Alt+Control+K')).toBe('Ctrl+Alt+Shift+K');
    expect(shortcutLabel(null)).toBe('');
  });

  it.each([
    ['CmdOrCtrl', false, 'Ctrl'],
    ['Shift+CmdOrCtrl', false, 'Ctrl+Shift'],
    ['CmdOrCtrl', true, '⌘'],
    ['Alt+CmdOrCtrl', true, '⌥⌘'],
  ])('writes the modifiers %s alone (on a Mac: %s) as %s', (modifiers, mac, label) => {
    expect(modifiersLabel(modifiers, mac)).toBe(label);
  });

  it('shows every key the menus name as Windows and Linux write it', () => {
    expect(shortcutLabel('CmdOrCtrl+Slash')).toBe('Ctrl+/');
    expect(shortcutLabel('CmdOrCtrl+Shift+BracketLeft')).toBe('Ctrl+Shift+[');
    expect(shortcutLabel('CmdOrCtrl+Shift+BracketRight')).toBe('Ctrl+Shift+]');
    expect(shortcutLabel('Alt+ArrowRight')).toBe('Alt+→');
    expect(shortcutLabel('F5')).toBe('F5');
    expect(shortcutLabel('')).toBe('');
  });

  it.each([
    ['CmdOrCtrl+W', '⌘W'],
    ['Shift+CmdOrCtrl+O', '⇧⌘O'],
    ['CmdOrCtrl+Shift+T', '⇧⌘T'],
    ['Alt+CmdOrCtrl+Digit2', '⌥⌘2'],
    ['Ctrl+CmdOrCtrl+S', '⌃⌘S'],
    ['Ctrl+Shift+Tab', '⌃⇧Tab'],
    ['CmdOrCtrl+Shift+Slash', '⇧⌘/'],
    ['CmdOrCtrl+Comma', '⌘,'],
    ['CmdOrCtrl+BracketLeft', '⌘['],
    ['Option+Command+F', '⌥⌘F'],
    ['F1', 'F1'],
  ])('on a Mac, %s is %s: symbols in the Mac’s order', (accelerator, shown) => {
    expect(shortcutLabel(accelerator, true)).toBe(shown);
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

  it('listens on a channel and reports the state through the app’s commands', async () => {
    const asked: [string, unknown][] = [];
    mockIPC((command, args) => {
      asked.push([command, command === 'menu_state' ? (args as { shown: unknown }).shown : null]);
    });
    await listenForMenu(() => {});
    await reportMenuState(SHOWN);
    expect(asked).toEqual([
      ['subscribe_menu', null],
      ['menu_state', SHOWN],
    ]);

    clearMocks();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no app');
    });
    await reportMenuState(SHOWN);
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
});
