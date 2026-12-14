import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import AppMenus from '../../src/lib/shell/AppMenus.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

// The menus are the app's
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  inApp: true,
}));

/** The window commands the page sent */
let sent: string[] = [];

/** The app's menus, as its `menu` command gives them on Windows and Linux: a few items with shortcuts */
const MENUS = [
  {
    label: 'File',
    windows: false,
    entries: [
      { type: 'item', action: { kind: 'quit' }, label: 'Exit', accelerator: 'Ctrl+Q', checked: null },
      { type: 'item', action: { kind: 'settings' }, label: 'Settings…', accelerator: 'CmdOrCtrl+Comma', checked: null },
    ],
  },
  {
    label: 'View',
    windows: false,
    entries: [
      {
        type: 'item',
        action: { kind: 'toggle_filters' },
        label: 'Show Filters',
        accelerator: 'Alt+CmdOrCtrl+F',
        checked: false,
      },
      // A shortcut a field edits with, to see it stays the field's
      {
        type: 'submenu',
        label: 'More',
        entries: [
          { type: 'item', action: { kind: 'copy_link' }, label: 'Copy', accelerator: 'CmdOrCtrl+C', checked: null },
        ],
      },
    ],
  },
];

describe('AppMenus: the menu’s shortcuts on Windows and Linux (ATM-1024)', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.filtersOpen = false;
    sent = [];
    mockIPC((command) => {
      if (command === 'menu') return MENUS;
      sent.push(command);
      return null;
    });
  });
  afterEach(() => clearMocks());

  /** The menus drawn, their shortcuts read */
  async function drawn() {
    const view = render(AppMenus);
    await waitFor(() => expect(view.container.querySelectorAll('.app-menu-trigger')).toHaveLength(2));
    return view;
  }

  it('a shortcut runs its item, as a click does, and the browser’s own use of the key is stopped', async () => {
    await drawn();
    const key = new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', ctrlKey: true, altKey: true, cancelable: true });
    window.dispatchEvent(key);
    expect(dashboard.filtersOpen).toBe(true);
    expect(key.defaultPrevented).toBe(true);
    // Quit, as the drawn menu's Exit: this window closes
    await fireEvent.keyDown(window, { code: 'KeyQ', key: 'q', ctrlKey: true });
    await waitFor(() => expect(sent).toContain('close_window'));
  });

  it('only its exact modifiers: another key, or one more modifier, runs nothing', async () => {
    await drawn();
    const other = new KeyboardEvent('keydown', { code: 'KeyF', key: 'f', ctrlKey: true, cancelable: true });
    window.dispatchEvent(other);
    await fireEvent.keyDown(window, { code: 'KeyF', key: 'F', ctrlKey: true, altKey: true, shiftKey: true });
    expect(dashboard.filtersOpen).toBe(false);
    expect(other.defaultPrevented).toBe(false);
  });

  it('a key the page took already stays the page’s', async () => {
    await drawn();
    const taken = new KeyboardEvent('keydown', {
      code: 'KeyF',
      key: 'f',
      ctrlKey: true,
      altKey: true,
      cancelable: true,
    });
    taken.preventDefault();
    window.dispatchEvent(taken);
    expect(dashboard.filtersOpen).toBe(false);
  });

  it('in a field you type in, its editing keys stay its own; the menu’s other keys still run', async () => {
    const { container } = await drawn();
    const field = document.createElement('input');
    container.append(field);
    const copy = new KeyboardEvent('keydown', {
      code: 'KeyC',
      key: 'c',
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    });
    field.dispatchEvent(copy);
    expect(copy.defaultPrevented).toBe(false);
    await fireEvent.keyDown(field, { code: 'KeyF', key: 'f', ctrlKey: true, altKey: true });
    expect(dashboard.filtersOpen).toBe(true);
  });
});
