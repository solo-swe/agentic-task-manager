import { describe, expect, it } from 'vitest';
import { DEFAULT_SHORTCUTS } from '$generated/shortcuts';
import {
  browserTakes,
  keyRows,
  recordedKey,
  refusalOf,
  withDefaultKeys,
  withKey,
  withKeyMoved,
} from '../../src/lib/key-settings';
import { keymapOf, type KeyPress } from '../../src/lib/shortcuts';

const MAC = keymapOf([], true);
const OTHERS = keymapOf([], false);
const press = (code: string, more: Partial<KeyPress> = {}): KeyPress => ({
  key: '',
  code,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...more,
});

describe('the rows of Settings ▸ Keys', () => {
  it('every action that has a key, once, each with what it does', () => {
    const rows = keyRows(true);
    expect(rows.map((r) => r.action)).toEqual(DEFAULT_SHORTCUTS.map((s) => s.action));
    expect(rows.every((r) => r.does.length > 0)).toBe(true);
  });

  it('grouped as the menus are, then the numbers and the pages’ own; Settings in the app’s menu on a Mac', () => {
    const groupOf = (mac: boolean, action: string) => keyRows(mac).find((r) => r.action === action)?.group;
    expect(groupOf(true, 'settings')).toBe('atm');
    expect(groupOf(false, 'settings')).toBe('File');
    expect(groupOf(true, 'find')).toBe('Edit');
    expect(groupOf(true, 'next_tab')).toBe('Window');
    expect(groupOf(true, 'project_tabs')).toBe('Numbers');
    expect(groupOf(true, 'add_to_inbox')).toBe('On every page');
    expect(groupOf(true, 'review_viewed')).toBe('On a code review');
  });
});

describe('the key a press records', () => {
  it.each<[string, KeyPress, boolean, string | null]>([
    ['⌘K on a Mac', press('KeyK', { metaKey: true }), true, 'CmdOrCtrl+K'],
    ['⌃⌘K on a Mac', press('KeyK', { metaKey: true, ctrlKey: true }), true, 'Ctrl+CmdOrCtrl+K'],
    ['Ctrl+Shift+K elsewhere', press('KeyK', { ctrlKey: true, shiftKey: true }), false, 'Shift+CmdOrCtrl+K'],
    ['Win+K elsewhere', press('KeyK', { metaKey: true }), false, 'Super+K'],
    ['⌥∫ by its place', press('KeyB', { altKey: true, key: '∫' }), true, 'Alt+B'],
    ['? as Shift+Slash', press('Slash', { shiftKey: true, key: '?' }), true, 'Shift+Slash'],
    ['F5', press('F5'), false, 'F5'],
    ['a digit', press('Digit7', { metaKey: true }), true, 'CmdOrCtrl+Digit7'],
    ['a modifier alone', press('MetaLeft', { metaKey: true }), true, null],
    ['a key atm can’t name', press('IntlBackslash'), true, null],
  ])('%s', (_, e, mac, combo) => {
    expect(recordedKey(e, mac, 'menu')).toBe(combo);
  });

  it('the numbers: their modifiers, as a digit is pressed with them; nothing for a letter or no modifier', () => {
    expect(recordedKey(press('Digit3', { metaKey: true, ctrlKey: true }), true, 'numbers')).toBe('Ctrl+CmdOrCtrl');
    expect(recordedKey(press('KeyA', { metaKey: true }), true, 'numbers')).toBeNull();
    expect(recordedKey(press('Digit3'), true, 'numbers')).toBeNull();
    expect(recordedKey(press('Digit0', { metaKey: true }), true, 'numbers')).toBeNull();
  });
});

describe('a key refused as it is pressed', () => {
  it('another action’s, which can be moved here', () => {
    expect(refusalOf('CmdOrCtrl+W', 'reload', MAC)).toEqual({ kind: 'taken', by: 'close_tab' });
    expect(refusalOf('Q', 'review_viewed', MAC)).toEqual({ kind: 'taken', by: 'add_to_inbox' });
  });

  it('a number pair’s digits are taken by it, and it by a key on one of them', () => {
    expect(refusalOf('CmdOrCtrl+Digit4', 'copy_link', MAC)).toEqual({ kind: 'taken', by: 'sidebar_entries' });
    expect(refusalOf('Alt+CmdOrCtrl', 'sidebar_entries', MAC)).toEqual({ kind: 'taken', by: 'project_tabs' });
    expect(refusalOf('Alt+CmdOrCtrl', 'switcher_entries', MAC)).toEqual({ kind: 'taken', by: 'project_tabs' });
  });

  it('a code review’s keys may share a menu item’s, as they take it first on their page; not one another’s', () => {
    expect(refusalOf('CmdOrCtrl+R', 'review_find', MAC)).toBeNull();
    expect(refusalOf('CmdOrCtrl+B', 'find', MAC)).toBeNull();
    expect(refusalOf('N', 'review_viewed', MAC)).toEqual({ kind: 'taken', by: 'review_next_change' });
  });

  it('the sidebar’s numbers and the project switcher’s may share theirs: never in force together (CR-651)', () => {
    expect(refusalOf('CmdOrCtrl', 'switcher_entries', MAC)).toBeNull();
    expect(refusalOf('CmdOrCtrl', 'sidebar_entries', OTHERS)).toBeNull();
    expect(refusalOf('CmdOrCtrl+Digit0', 'copy_link', MAC)).toEqual({ kind: 'taken', by: 'switcher_entries' });
  });

  it('its own key is no refusal', () => {
    expect(refusalOf('CmdOrCtrl+W', 'close_tab', MAC)).toBeNull();
  });

  it.each(['Shift+CmdOrCtrl+Digit3', 'Shift+CmdOrCtrl+Digit5', 'CmdOrCtrl+Q', 'CmdOrCtrl+Tab', 'Ctrl+CmdOrCtrl+Q'])(
    'the system’s on a Mac: %s',
    (combo) => {
      expect(refusalOf(combo, 'reload', MAC)).toEqual({ kind: 'system' });
    },
  );

  it.each(['Ctrl+Alt+Delete', 'Alt+F4', 'Alt+Tab', 'Super+E', 'Shift+Super+S'])(
    'the system’s on Windows and Linux: %s',
    (combo) => {
      expect(refusalOf(combo, 'reload', OTHERS)).toEqual({ kind: 'system' });
    },
  );

  it('a number pair whose digits the system takes', () => {
    expect(refusalOf('Shift+CmdOrCtrl', 'project_tabs', MAC)).toEqual({ kind: 'system' });
  });

  it.each(['Escape', 'Enter', 'Tab', 'ArrowLeft', 'ArrowDown'])('%s alone, which the page needs', (combo) => {
    expect(refusalOf(combo, 'review_viewed', MAC)).toEqual({ kind: 'page' });
  });

  it('with a modifier the page’s keys are free', () => {
    expect(refusalOf('Shift+Enter', 'review_viewed', MAC)).toBeNull();
  });

  it('a letter or digit with Alt alone on Windows and Linux, the menus’; fine on a Mac', () => {
    expect(refusalOf('Alt+K', 'reload', OTHERS)).toEqual({ kind: 'mnemonic' });
    expect(refusalOf('Alt+Digit4', 'reload', OTHERS)).toEqual({ kind: 'mnemonic' });
    expect(refusalOf('Alt', 'sidebar_entries', OTHERS)).toEqual({ kind: 'mnemonic' });
    expect(refusalOf('Alt+K', 'reload', MAC)).toBeNull();
    expect(refusalOf('Alt+F5', 'reload', OTHERS)).toBeNull();
  });

  it('a letter or digit with Ctrl+Alt on Windows and Linux, AltGr', () => {
    expect(refusalOf('Ctrl+Alt+K', 'reload', OTHERS)).toEqual({ kind: 'altgr' });
    expect(refusalOf('Alt+CmdOrCtrl+K', 'reload', OTHERS)).toEqual({ kind: 'altgr' });
    expect(refusalOf('Alt+CmdOrCtrl+K', 'reload', MAC)).toBeNull();
  });

  it('a key taken away frees it', () => {
    const map = keymapOf([{ action: 'close_tab', platform: 'mac', key: null }], true);
    expect(refusalOf('CmdOrCtrl+W', 'reload', map)).toBeNull();
  });
});

describe('a key a browser takes, in the app only', () => {
  it.each<[string, string, boolean, boolean]>([
    ['CmdOrCtrl+W', 'reload', true, true],
    ['Shift+CmdOrCtrl+T', 'reload', false, true],
    ['Ctrl+Tab', 'next_tab', true, true],
    ['Ctrl+Tab', 'next_tab', false, true],
    ['CmdOrCtrl', 'sidebar_entries', true, true],
    ['Alt+CmdOrCtrl', 'project_tabs', true, false],
    ['CmdOrCtrl+R', 'reload', true, false],
  ])('%s for %s (a Mac: %s): %s', (combo, action, mac, taken) => {
    expect(browserTakes(combo, action as never, mac)).toBe(taken);
  });
});

describe('the keys kept', () => {
  it('a change on this machine’s family, replacing its earlier one; the other family’s kept', () => {
    const keys = [
      { action: 'reload', platform: 'mac' as const, key: 'CmdOrCtrl+E' },
      { action: 'reload', platform: 'others' as const, key: 'F5' },
    ];
    expect(withKey(keys, 'reload', 'CmdOrCtrl+J', true)).toEqual([
      { action: 'reload', platform: 'others', key: 'F5' },
      { action: 'reload', platform: 'mac', key: 'CmdOrCtrl+J' },
    ]);
  });

  it('taken away is kept as none; set to its default it is no longer kept', () => {
    expect(withKey([], 'reload', null, true)).toEqual([{ action: 'reload', platform: 'mac', key: null }]);
    expect(withKey([{ action: 'reload', platform: 'mac', key: 'F5' }], 'reload', 'CmdOrCtrl+R', true)).toEqual([]);
  });

  it('moved here: this action gets it, the one that had it none', () => {
    expect(withKeyMoved([], 'reload', 'CmdOrCtrl+W', 'close_tab', true)).toEqual([
      { action: 'close_tab', platform: 'mac', key: null },
      { action: 'reload', platform: 'mac', key: 'CmdOrCtrl+W' },
    ]);
  });

  it('Reset: one action’s, or all on this family; the other family’s kept', () => {
    const keys = [
      { action: 'reload', platform: 'mac' as const, key: 'F5' },
      { action: 'find', platform: 'mac' as const, key: null },
      { action: 'reload', platform: 'others' as const, key: 'F5' },
    ];
    expect(withDefaultKeys(keys, true, 'reload')).toEqual([keys[1], keys[2]]);
    expect(withDefaultKeys(keys, true)).toEqual([keys[2]]);
  });
});
