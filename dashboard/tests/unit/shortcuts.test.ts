import { describe, expect, it } from 'vitest';
import { DEFAULT_SHORTCUTS } from '$generated/shortcuts';
import {
  familyOf,
  heldLabel,
  keyLabel,
  keymapOf,
  modifiersHeld,
  numberLabel,
  numberPressed,
  pressed,
  type KeyPress,
} from '../../src/lib/shortcuts';

const MAC = keymapOf([], true);
const OTHERS = keymapOf([], false);
const key = (k: string, code: string, more: Partial<KeyPress> = {}): KeyPress => ({
  key: k,
  code,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  ...more,
});

describe('the keys in force', () => {
  it('the defaults of this machine’s platform family', () => {
    expect(MAC.keys.toggle_sidebar).toBe('Ctrl+CmdOrCtrl+S');
    expect(OTHERS.keys.toggle_sidebar).toBe('Ctrl+B');
    expect(Object.keys(MAC.keys)).toEqual(DEFAULT_SHORTCUTS.map((s) => s.action));
  });

  it('the user’s changes on this family over them, a key taken away as none; another family’s and unknown actions ignored', () => {
    const map = keymapOf(
      [
        { action: 'add_to_inbox', platform: 'mac', key: 'I' },
        { action: 'show_keys', platform: 'mac', key: null },
        { action: 'review_viewed', platform: 'others', key: 'X' },
        { action: 'no_such_action', platform: 'mac', key: 'Z' },
      ],
      true,
    );
    expect(map.keys.add_to_inbox).toBe('I');
    expect(map.keys.show_keys).toBeNull();
    expect(map.keys.review_viewed).toBe('V');
    expect('no_such_action' in map.keys).toBe(false);
  });

  it('the family of a Mac and of the others', () => {
    expect([familyOf(true), familyOf(false)]).toEqual(['mac', 'others']);
  });
});

describe('a key pressed', () => {
  it.each<[string, KeyPress, boolean]>([
    ['q', key('q', 'KeyQ'), true],
    ['Q with Caps Lock', key('Q', 'KeyQ'), true],
    ['Shift+Q', key('Q', 'KeyQ', { shiftKey: true }), false],
    ['⌘Q', key('q', 'KeyQ', { metaKey: true }), false],
    ['q’s place on another keyboard, typing a', key('a', 'KeyQ'), false],
  ])('%s is the inbox’s key: %s', (_, e, is) => {
    expect(pressed(e, MAC, 'add_to_inbox')).toBe(is);
  });

  it.each<[string, KeyPress, boolean]>([
    ['?', key('?', 'Slash', { shiftKey: true }), true],
    ['? typed as ⇧ß on a German keyboard', key('?', 'Minus', { shiftKey: true }), true],
    ['? typed without Shift', key('?', 'Slash'), true],
    ['/', key('/', 'Slash'), false],
    ['⌘?', key('?', 'Slash', { metaKey: true, shiftKey: true }), false],
  ])('%s is the list’s key: %s', (_, e, is) => {
    expect(pressed(e, MAC, 'show_keys')).toBe(is);
  });

  it('CmdOrCtrl is ⌘ on a Mac and Ctrl elsewhere', () => {
    expect(pressed(key('f', 'KeyF', { metaKey: true }), MAC, 'review_find')).toBe(true);
    expect(pressed(key('f', 'KeyF', { ctrlKey: true }), MAC, 'review_find')).toBe(false);
    expect(pressed(key('f', 'KeyF', { ctrlKey: true }), OTHERS, 'review_find')).toBe(true);
    expect(pressed(key('f', 'KeyF', { metaKey: true }), OTHERS, 'review_find')).toBe(false);
  });

  it('with ⌥ by the key’s place, as ⌥ changes the character on a Mac', () => {
    expect(pressed(key('∫', 'KeyB', { metaKey: true, altKey: true }), MAC, 'review_threads_sidebar')).toBe(true);
    const map = keymapOf([{ action: 'review_next_file', platform: 'mac', key: 'Alt+BracketRight' }], true);
    expect(pressed(key('‘', 'BracketRight', { altKey: true }), map, 'review_next_file')).toBe(true);
    expect(pressed(key(']', 'BracketRight'), map, 'review_next_file')).toBe(false);
  });

  it('a digit by its place, as Shift changes its character; a named key by its name', () => {
    const map = keymapOf(
      [
        { action: 'add_to_inbox', platform: 'others', key: 'Shift+Digit1' },
        { action: 'show_keys', platform: 'others', key: 'F2' },
      ],
      false,
    );
    expect(pressed(key('!', 'Digit1', { shiftKey: true }), map, 'add_to_inbox')).toBe(true);
    expect(pressed(key('1', 'Digit1'), map, 'add_to_inbox')).toBe(false);
    expect(pressed(key('F2', 'F2'), map, 'show_keys')).toBe(true);
    expect(pressed(key('F2', 'F2', { altKey: true }), map, 'show_keys')).toBe(false);
  });

  it('a key taken away is never pressed', () => {
    const map = keymapOf([{ action: 'add_to_inbox', platform: 'mac', key: null }], true);
    expect(pressed(key('q', 'KeyQ'), map, 'add_to_inbox')).toBe(false);
  });
});

describe('the numbers’ modifiers', () => {
  it('held: a modifier going down that leaves exactly the pair held', () => {
    expect(
      modifiersHeld({ key: 'Alt', metaKey: true, altKey: true, ctrlKey: false, shiftKey: false }, MAC, 'project_tabs'),
    ).toBe(true);
    expect(
      modifiersHeld(
        { key: 'Meta', metaKey: true, altKey: false, ctrlKey: false, shiftKey: false },
        MAC,
        'project_tabs',
      ),
    ).toBe(false);
    expect(
      modifiersHeld({ key: 'k', metaKey: true, altKey: true, ctrlKey: false, shiftKey: false }, MAC, 'project_tabs'),
    ).toBe(false);
  });

  it.each<[string, Partial<KeyPress>, number | null]>([
    ['Digit1', { metaKey: true, altKey: true }, 1],
    ['Digit9', { metaKey: true, altKey: true }, 9],
    ['Digit0', { metaKey: true, altKey: true }, null],
    ['KeyA', { metaKey: true, altKey: true }, null],
    ['Digit2', { metaKey: true }, null],
    ['Digit2', { metaKey: true, altKey: true, shiftKey: true }, null],
  ])('%s with %j: the tab bar’s %s on a Mac', (code, more, n) => {
    expect(numberPressed(key('', code, more), MAC, 'project_tabs')).toBe(n);
  });

  it('Ctrl+Shift and Ctrl elsewhere; a pair changed or taken away as set', () => {
    expect(numberPressed(key('@', 'Digit2', { ctrlKey: true, shiftKey: true }), OTHERS, 'project_tabs')).toBe(2);
    expect(numberPressed(key('3', 'Digit3', { ctrlKey: true }), OTHERS, 'sidebar_entries')).toBe(3);
    const map = keymapOf(
      [
        { action: 'sidebar_entries', platform: 'others', key: 'Alt' },
        { action: 'project_tabs', platform: 'others', key: null },
      ],
      false,
    );
    expect(numberPressed(key('3', 'Digit3', { altKey: true }), map, 'sidebar_entries')).toBe(3);
    expect(numberPressed(key('3', 'Digit3', { ctrlKey: true }), map, 'sidebar_entries')).toBeNull();
    expect(numberPressed(key('@', 'Digit2', { ctrlKey: true, shiftKey: true }), map, 'project_tabs')).toBeNull();
  });

  it('the project switcher’s count from 0, All projects (ATM-1414); the others from 1', () => {
    expect(numberPressed(key('0', 'Digit0', { ctrlKey: true }), MAC, 'switcher_entries')).toBe(0);
    expect(numberPressed(key('9', 'Digit9', { ctrlKey: true }), MAC, 'switcher_entries')).toBe(9);
    expect(numberPressed(key(')', 'Digit0', { altKey: true, shiftKey: true }), OTHERS, 'switcher_entries')).toBe(0);
    expect(numberPressed(key('0', 'Digit0', { metaKey: true }), MAC, 'sidebar_entries')).toBeNull();
  });
});

describe('how the keys read', () => {
  it.each<[Parameters<typeof keyLabel>[1], boolean, string]>([
    ['add_to_inbox', true, 'q'],
    ['show_keys', true, '?'],
    ['review_next_file', false, ']'],
    ['review_previous_thread', true, 'Shift+C'],
    ['review_find', true, '⌘F'],
    ['review_threads_sidebar', false, 'Ctrl+Alt+B'],
    ['help', true, '⇧⌘/'],
  ])('%s (on a Mac: %s) as %s', (action, mac, label) => {
    expect(keyLabel(mac ? MAC : OTHERS, action)).toBe(label);
  });

  it('the numbers and their modifiers held', () => {
    expect(numberLabel(MAC, 'project_tabs', 4)).toBe('⌥⌘4');
    expect(numberLabel(OTHERS, 'project_tabs', 4)).toBe('Ctrl+Shift+4');
    expect(heldLabel(MAC, 'sidebar_entries')).toBe('⌘');
    expect(heldLabel(OTHERS, 'project_tabs')).toBe('Ctrl+Shift');
  });

  it('a key taken away reads as none', () => {
    const map = keymapOf(
      [
        { action: 'add_to_inbox', platform: 'mac', key: null },
        { action: 'project_tabs', platform: 'mac', key: null },
      ],
      true,
    );
    expect([
      keyLabel(map, 'add_to_inbox'),
      numberLabel(map, 'project_tabs', 1),
      heldLabel(map, 'project_tabs'),
    ]).toEqual([null, null, null]);
  });
});
