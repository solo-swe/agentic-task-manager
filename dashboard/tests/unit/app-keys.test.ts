import { describe, expect, it } from 'vitest';
import type { MenuDef } from '../../src/lib/api/menu';
import {
  appKeys,
  everywhereKeys,
  isKeysKey,
  levelUpTarget,
  menuKeys,
  ownKeys,
  switcherTarget,
} from '../../src/lib/app-keys';
import { keymapOf } from '../../src/lib/shortcuts';

const MAC = keymapOf([], true);
const OTHERS = keymapOf([], false);
const press = (key: string, more: Partial<Parameters<typeof isKeysKey>[0]> = {}) => ({
  key,
  code: '',
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: key === '?',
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
    expect(isKeysKey(press('?'), MAC)).toBe(true);
    expect(isKeysKey(press('?', { target: inside(null) }), OTHERS)).toBe(true);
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
    expect(isKeysKey(e, MAC)).toBe(false);
  });

  it('its key as changed opens it, ? no longer; taken away, nothing does', () => {
    const map = keymapOf([{ action: 'show_keys', platform: 'mac', key: 'K' }], true);
    expect(isKeysKey(press('k'), map)).toBe(true);
    expect(isKeysKey(press('?'), map)).toBe(false);
    const none = keymapOf([{ action: 'show_keys', platform: 'mac', key: null }], true);
    expect(isKeysKey(press('?'), none)).toBe(false);
  });
});

describe('⌫ goes one level up under the zoom shell (ATM-1397)', () => {
  const sources = {
    workspaces: [{ id: 'default', name: '' }],
    projects: [
      { id: 'atm', name: 'atm' },
      { id: 'web', name: 'web' },
    ],
  };
  const backspace = (more: Partial<Parameters<typeof isKeysKey>[0]> = {}) => press('Backspace', more);

  it('from the only project’s level: nowhere, as it is the top', () => {
    const only = { ...sources, projects: [{ id: 'atm', name: 'atm' }] };
    expect(levelUpTarget(backspace(), MAC, '/projects/atm', only)).toBe(null);
  });

  it.each([
    ['an item: its view', '/projects/atm/reviews/CR-4', '/projects/atm/reviews'],
    ['a view: its project’s level', '/projects/atm/kanban', '/projects/atm'],
    ['a project’s level: the workspace’s page', '/projects/atm', '/projects'],
    ['the top: nowhere', '/projects', null],
  ])('from %s', (_, address, up) => {
    expect(levelUpTarget(backspace(), MAC, address, sources)).toBe(up);
  });

  it.each([
    ['in a field', backspace({ target: inside('input') })],
    ['in a text box', backspace({ target: inside('textarea') })],
    ['in an editor', backspace({ target: inside('[contenteditable="true"]') })],
    ['held down', backspace({ repeat: true })],
    ['another key', press('Delete')],
    ['with ⌘', backspace({ metaKey: true })],
  ])('%s: nothing', (_, e) => {
    expect(levelUpTarget(e, MAC, '/projects/atm/kanban', sources)).toBeNull();
  });

  it('its key as changed does it; taken away, nothing does', () => {
    const map = keymapOf([{ action: 'level_up', platform: 'mac', key: 'U' }], true);
    expect(levelUpTarget(press('u'), map, '/projects/atm/kanban', sources)).toBe('/projects/atm');
    const none = keymapOf([{ action: 'level_up', platform: 'mac', key: null }], true);
    expect(levelUpTarget(backspace(), none, '/projects/atm/kanban', sources)).toBeNull();
  });

  it('listed under the zoom shell only', () => {
    expect(everywhereKeys(MAC).map((r) => r.does)).not.toContain('One level up');
    expect(everywhereKeys(MAC, true).find((r) => r.does === 'One level up')?.keys).toEqual(['Backspace']);
  });
});

describe('the project switcher’s numbers (ATM-1414)', () => {
  const entry = (number: number) => ({
    number,
    label: `#${number}`,
    address: `/to/${number}`,
    current: false,
  });
  const entries = { bar: [0, 1, 2, 3, 4, 5].map(entry), more: [6, 7].map(entry) };
  const digit = (n: number, more: Partial<Parameters<typeof isKeysKey>[0]> = {}) =>
    press(String(n), { code: `Digit${n}`, ctrlKey: true, ...more });

  it.each([0, 1, 5, 6, 7])('⌃%i goes to that entry, in the bar or its menu', (n) => {
    expect(switcherTarget(digit(n), MAC, entries)).toBe(`/to/${n}`);
  });

  it('Alt+Shift and a digit on Windows and Linux', () => {
    expect(switcherTarget(digit(2, { ctrlKey: false, altKey: true, shiftKey: true }), OTHERS, entries)).toBe('/to/2');
    expect(switcherTarget(digit(2), OTHERS, entries)).toBeNull();
  });

  it.each([
    ['a number past the entries', digit(8)],
    ['in a field', digit(1, { target: inside('input') })],
    ['in an editor', digit(1, { target: inside('[contenteditable="true"]') })],
    ['held down', digit(1, { repeat: true })],
    ['with ⌘ too', digit(1, { metaKey: true })],
    ['the sidebar’s ⌘ alone', digit(1, { ctrlKey: false, metaKey: true })],
    ['a digit with no modifier', digit(1, { ctrlKey: false })],
  ])('%s: nothing', (_, e) => {
    expect(switcherTarget(e, MAC, entries)).toBeNull();
  });

  it('no switcher on the page: nothing', () => {
    expect(switcherTarget(digit(1), MAC, null)).toBeNull();
  });

  it('its pair as changed does it; taken away, nothing does', () => {
    const map = keymapOf([{ action: 'switcher_entries', platform: 'mac', key: 'Alt+Shift' }], true);
    expect(switcherTarget(digit(3, { ctrlKey: false, altKey: true, shiftKey: true }), map, entries)).toBe('/to/3');
    const none = keymapOf([{ action: 'switcher_entries', platform: 'mac', key: null }], true);
    expect(switcherTarget(digit(3), none, entries)).toBeNull();
  });

  it('listed under the zoom shell only', () => {
    const listed = (zoom: boolean) =>
      everywhereKeys(MAC, zoom).find((r) => r.does.startsWith('The project switcher’s'));
    expect(listed(false)).toBeUndefined();
    expect(listed(true)?.keys).toEqual(['⌃0 to ⌃9']);
    const none = keymapOf([{ action: 'switcher_entries', platform: 'mac', key: null }], true);
    expect(everywhereKeys(none, true).some((r) => r.does.startsWith('The project switcher’s'))).toBe(false);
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
    const rows = appKeys(MENUS, MAC, true);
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

  it('under the zoom shell, the numbers should be the tabs’, with no held numbers to show (ATM-1453)', () => {
    expect(ownKeys(MAC, true, true).map((r) => [r.keys.join(' '), r.does])).toEqual([
      ['⌘1 to ⌘8 ⌘9', 'The tabs in order; the last one'],
      ['⌥⌘1 to ⌥⌘9', 'The project’s tabs in their order'],
      ['Hold ⌥⌘', 'The tab bar’s numbers'],
    ]);
  });

  it('on Windows and Linux, Ctrl and Ctrl+Shift', () => {
    expect(ownKeys(OTHERS, true).map((r) => r.keys.join(' '))).toEqual([
      'Ctrl+1 to Ctrl+8 Ctrl+9',
      'Hold Ctrl',
      'Ctrl+Shift+1 to Ctrl+Shift+9',
      'Hold Ctrl+Shift',
    ]);
  });

  it('in a browser: the tabs’ keys, q and ?; no sidebar and no menus, whatever is given', () => {
    expect(appKeys(MENUS, MAC, false)).toEqual([...ownKeys(MAC, false), ...everywhereKeys(MAC)]);
    expect(ownKeys(MAC, false).map((r) => r.keys.join(' '))).toEqual(['⌥⌘1 to ⌥⌘9', 'Hold ⌥⌘']);
  });

  it('the keys in force: a changed pair and a changed key as set, those taken away left out', () => {
    const map = keymapOf(
      [
        { action: 'project_tabs', platform: 'mac', key: 'Ctrl+CmdOrCtrl' },
        { action: 'sidebar_entries', platform: 'mac', key: null },
        { action: 'add_to_inbox', platform: 'mac', key: 'Shift+I' },
        { action: 'show_keys', platform: 'mac', key: null },
        { action: 'add_to_inbox', platform: 'others', key: 'J' },
      ],
      true,
    );
    expect(appKeys([], map, true).map((r) => r.keys.join(' '))).toEqual(['⌃⌘1 to ⌃⌘9', 'Hold ⌃⌘', 'Shift+I']);
  });
});
