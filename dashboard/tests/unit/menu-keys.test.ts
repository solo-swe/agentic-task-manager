import { describe, expect, it } from 'vitest';
import type { MenuAction, MenuDef } from '../../src/lib/api/menu';
import { actionForKey, menuShortcuts, shortcutOf, tabAliases, type PressedKey } from '../../src/lib/menu-keys';

const act = (kind: string) => ({ kind }) as MenuAction;

function press(code: string, mods: Partial<PressedKey> = {}): PressedKey {
  return { code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, repeat: false, ...mods };
}

function menus(...items: [string, string | null][]): MenuDef[] {
  const entries = items.map(([kind, accelerator]) => ({
    type: 'item' as const,
    action: act(kind),
    label: kind,
    accelerator,
    checked: null,
  }));
  return [
    { label: 'File', windows: false, entries: [...entries.slice(0, -1), { type: 'separator' }] },
    { label: 'More', windows: false, entries: [{ type: 'submenu', label: 'Sub', entries: entries.slice(-1) }] },
  ];
}

describe('shortcutOf (ATM-1024)', () => {
  it.each([
    ['CmdOrCtrl+Comma', { code: 'Comma', ctrl: true }],
    ['CmdOrCtrl+Shift+T', { code: 'KeyT', ctrl: true, shift: true }],
    ['Alt+CmdOrCtrl+Digit3', { code: 'Digit3', ctrl: true, alt: true }],
    ['Ctrl+B', { code: 'KeyB', ctrl: true }],
    ['ctrl+b', { code: 'KeyB', ctrl: true }],
    ['Alt+ArrowLeft', { code: 'ArrowLeft', alt: true }],
    ['F1', { code: 'F1' }],
    ['Ctrl+Shift+Tab', { code: 'Tab', ctrl: true, shift: true }],
    ['Shift+CmdOrCtrl+O', { code: 'KeyO', ctrl: true, shift: true }],
    ['CommandOrControl+1', { code: 'Digit1', ctrl: true }],
    ['Super+K', { code: 'KeyK', meta: true }],
    ['Option+Slash', { code: 'Slash', alt: true }],
  ])('%s', (accelerator, expected) => {
    expect(shortcutOf(accelerator, act('find'))).toEqual({
      ctrl: false,
      alt: false,
      shift: false,
      meta: false,
      action: act('find'),
      ...expected,
    });
  });

  it.each(['', 'Ctrl+', 'Hyper+K', 'Ctrl+%', 'Ctrl+arrowleft'])(
    '%j is none: a part Tauri doesn’t name',
    (accelerator) => {
      expect(shortcutOf(accelerator, act('find'))).toBeNull();
    },
  );
});

describe('menuShortcuts (ATM-1024)', () => {
  it('every item with a shortcut, a submenu’s too; none for one without, or one it can’t read', () => {
    const found = menuShortcuts(
      menus(['close_tab', 'CmdOrCtrl+W'], ['copy_link', null], ['find', 'Hyper+F'], ['help', 'F1']),
    );
    expect(found.map((s) => [s.action.kind, s.code])).toEqual([
      ['close_tab', 'KeyW'],
      ['help', 'F1'],
    ]);
  });

  it('none in no menus', () => {
    expect(menuShortcuts([])).toEqual([]);
  });
});

describe('actionForKey (ATM-1024)', () => {
  const shortcuts = menuShortcuts(
    menus(
      ['close_tab', 'CmdOrCtrl+W'],
      ['toggle_filters', 'Shift+CmdOrCtrl+Digit3'],
      ['back', 'Alt+ArrowLeft'],
      ['next_tab', 'Ctrl+Tab'],
      ['previous_tab', 'Ctrl+Shift+Tab'],
      ['find', 'CmdOrCtrl+F'],
      ['copy_link', 'CmdOrCtrl+C'],
      ['help', 'F1'],
    ),
  );

  it('the item pressed with exactly its modifiers', () => {
    expect(actionForKey(press('KeyW', { ctrlKey: true }), shortcuts, false)).toEqual(act('close_tab'));
    expect(actionForKey(press('Digit3', { ctrlKey: true, shiftKey: true }), shortcuts, false)).toEqual(
      act('toggle_filters'),
    );
    expect(actionForKey(press('ArrowLeft', { altKey: true }), shortcuts, false)).toEqual(act('back'));
    expect(actionForKey(press('F1'), shortcuts, false)).toEqual(act('help'));
    expect(actionForKey(press('Tab', { ctrlKey: true, shiftKey: true }), shortcuts, false)).toEqual(
      act('previous_tab'),
    );
  });

  it.each([
    ['without its modifier', press('KeyW')],
    ['with one more', press('KeyW', { ctrlKey: true, shiftKey: true })],
    ['with another', press('KeyW', { altKey: true })],
    ['with the Windows key for Ctrl', press('KeyW', { metaKey: true })],
    ['Ctrl and a digit alone (the Projects rows’, ATM-961)', press('Digit3', { ctrlKey: true })],
    ['a key of no item', press('KeyK', { ctrlKey: true })],
    ['F1 with a modifier', press('F1', { shiftKey: true })],
  ])('nothing %s', (_, key) => {
    expect(actionForKey(key, shortcuts, false)).toBeNull();
  });

  it('a key held down runs once, but stepping through tabs and the history goes on', () => {
    expect(actionForKey(press('KeyW', { ctrlKey: true, repeat: true }), shortcuts, false)).toBeNull();
    expect(actionForKey(press('Tab', { ctrlKey: true, repeat: true }), shortcuts, false)).toEqual(act('next_tab'));
    expect(actionForKey(press('ArrowLeft', { altKey: true, repeat: true }), shortcuts, false)).toEqual(act('back'));
  });

  it('in a field you type in, the keys it edits with stay its own; the others still run', () => {
    expect(actionForKey(press('KeyC', { ctrlKey: true }), shortcuts, true)).toBeNull();
    expect(actionForKey(press('KeyC', { ctrlKey: true }), shortcuts, false)).toEqual(act('copy_link'));
    expect(actionForKey(press('KeyW', { ctrlKey: true }), shortcuts, true)).toEqual(act('close_tab'));
    expect(actionForKey(press('KeyF', { ctrlKey: true }), shortcuts, true)).toEqual(act('find'));
    expect(actionForKey(press('ArrowLeft', { altKey: true }), shortcuts, true)).toEqual(act('back'));
  });

  it('a field keeps its arrows and deleting keys, with Ctrl or Shift', () => {
    const editing = menuShortcuts(
      menus(['back', 'Ctrl+ArrowLeft'], ['forward', 'Shift+End'], ['reload', 'Ctrl+Backspace']),
    );
    expect(actionForKey(press('ArrowLeft', { ctrlKey: true }), editing, true)).toBeNull();
    expect(actionForKey(press('End', { shiftKey: true }), editing, true)).toBeNull();
    expect(actionForKey(press('Backspace', { ctrlKey: true }), editing, true)).toBeNull();
    expect(actionForKey(press('ArrowLeft', { ctrlKey: true }), editing, false)).toEqual(act('back'));
  });

  it('nothing without shortcuts', () => {
    expect(actionForKey(press('KeyW', { ctrlKey: true }), [], false)).toBeNull();
  });
});

describe('tabAliases (ATM-1320)', () => {
  it('Ctrl+F4 closes the tab, Ctrl+PageDown and Ctrl+PageUp step, as the menus’ own items do', () => {
    const own = menuShortcuts(
      menus(['close_tab', 'CmdOrCtrl+W'], ['next_tab', 'Ctrl+Tab'], ['previous_tab', 'Ctrl+Shift+Tab']),
    );
    const all = [...own, ...tabAliases(own)];
    expect(actionForKey(press('F4', { ctrlKey: true }), all, false)).toEqual(act('close_tab'));
    expect(actionForKey(press('PageDown', { ctrlKey: true }), all, false)).toEqual(act('next_tab'));
    expect(actionForKey(press('PageUp', { ctrlKey: true }), all, false)).toEqual(act('previous_tab'));
    expect(actionForKey(press('PageDown', { ctrlKey: true, repeat: true }), all, false)).toEqual(act('next_tab'));
    expect(actionForKey(press('F4'), all, false)).toBeNull();
    expect(actionForKey(press('F4', { altKey: true }), all, false)).toBeNull();
  });

  it('none for an item the menus don’t have', () => {
    const own = menuShortcuts(menus(['close_tab', 'CmdOrCtrl+W'], ['help', 'F1']));
    expect(tabAliases(own).map((s) => [s.action.kind, s.code])).toEqual([['close_tab', 'F4']]);
    expect(tabAliases([])).toEqual([]);
  });
});
