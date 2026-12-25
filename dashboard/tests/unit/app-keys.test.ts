import { describe, expect, it } from 'vitest';
import type { MenuDef } from '../../src/lib/api/menu';
import { appKeys, everywhereKeys, isKeysKey, menuKeys, ownKeys } from '../../src/lib/app-keys';

const press = (key: string, more: Partial<Parameters<typeof isKeysKey>[0]> = {}) => ({
  key,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  repeat: false,
  target: null,
  ...more,
});
const inside = (field: string | null) =>
  ({
    closest: (selector: string) => (field && selector.split(', ').includes(field) ? {} : null),
  }) as unknown as EventTarget;

describe('? opens the list (§3.6)', () => {
  it('? alone, outside a field, does', () => {
    expect(isKeysKey(press('?'))).toBe(true);
    expect(isKeysKey(press('?', { target: inside(null) }))).toBe(true);
  });

  it.each([
    ['another key', press('/')],
    ['with ⌘', press('?', { metaKey: true })],
    ['with Ctrl', press('?', { ctrlKey: true })],
    ['with Alt', press('?', { altKey: true })],
    ['held down', press('?', { repeat: true })],
    ['in a text box', press('?', { target: inside('textarea') })],
    ['in a field', press('?', { target: inside('input') })],
    ['in an editable block', press('?', { target: inside('[contenteditable="true"]') })],
  ])('%s: no', (_, e) => {
    expect(isKeysKey(e)).toBe(false);
  });
});

const MENUS: MenuDef[] = [
  {
    label: 'File',
    windows: false,
    entries: [
      { type: 'item', action: { kind: 'close_tab' }, label: 'Close Tab', accelerator: 'CmdOrCtrl+W', checked: null },
      { type: 'item', action: { kind: 'quick_add' }, label: 'Add to Inbox…', accelerator: null, checked: null },
      { type: 'separator' },
      { type: 'item', action: { kind: 'settings' }, label: 'Settings…', accelerator: 'CmdOrCtrl+Comma', checked: null },
    ],
  },
  {
    label: 'View',
    windows: false,
    entries: [
      {
        type: 'item',
        action: { kind: 'view', id: 'kanban' },
        label: 'Kanban',
        accelerator: 'Alt+CmdOrCtrl+Digit1',
        checked: true,
      },
      { type: 'system', item: 'fullscreen' },
      {
        type: 'submenu',
        label: 'More',
        entries: [
          { type: 'item', action: { kind: 'next_tab' }, label: 'Next Tab', accelerator: 'Ctrl+Tab', checked: null },
        ],
      },
    ],
  },
];

describe('the menus’ keys', () => {
  it('each item with a key, in order, submenus too, “…” dropped; a project’s tabs and items without one left out', () => {
    expect(menuKeys(MENUS, true)).toEqual([
      { keys: ['⌘W'], does: 'Close Tab' },
      { keys: ['⌘,'], does: 'Settings' },
      { keys: ['⌃Tab'], does: 'Next Tab' },
    ]);
  });

  it('on Windows and Linux, as written there, with the tab items’ other keys', () => {
    expect(menuKeys(MENUS, false)).toEqual([
      { keys: ['Ctrl+W', 'Ctrl+F4'], does: 'Close Tab' },
      { keys: ['Ctrl+,'], does: 'Settings' },
      { keys: ['Ctrl+Tab', 'Ctrl+PageDown'], does: 'Next Tab' },
    ]);
  });

  it('none without menus', () => {
    expect(menuKeys([], true)).toEqual([]);
  });
});

describe('the app’s part of the list', () => {
  it('in the app: the entries’ and tabs’ numbers, the menus’ keys, then q and ?', () => {
    const rows = appKeys(MENUS, true, true);
    expect(rows.map((r) => r.keys.join(' '))).toEqual([
      '⌘1 to ⌘8 ⌘9',
      'Hold ⌘',
      '⌥⌘1 to ⌥⌘9',
      'Hold ⌥⌘',
      '⌘W',
      '⌘,',
      '⌃Tab',
      'q',
      '?',
    ]);
  });

  it('on Windows and Linux, Ctrl and Ctrl+Shift', () => {
    expect(ownKeys(false, true).map((r) => r.keys.join(' '))).toEqual([
      'Ctrl+1 to Ctrl+8 Ctrl+9',
      'Hold Ctrl',
      'Ctrl+Shift+1 to Ctrl+Shift+9',
      'Hold Ctrl+Shift',
    ]);
  });

  it('in a browser: the tabs’ keys, q and ?; no sidebar and no menus, whatever is given', () => {
    expect(appKeys(MENUS, true, false)).toEqual([...ownKeys(true, false), ...everywhereKeys()]);
    expect(ownKeys(true, false).map((r) => r.keys.join(' '))).toEqual(['⌥⌘1 to ⌥⌘9', 'Hold ⌥⌘']);
  });
});
