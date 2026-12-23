import { describe, expect, it } from 'vitest';
import {
  isQuickAddKey,
  shortcutLabel,
  shortcutOf,
  startingProject,
  type QuickAddPress,
  type ShortcutPress,
} from '../../src/lib/quick-add';

// The quick add's key and the project it opens on (ATM-1173)
const field = (selector: string) => ({ closest: (s: string) => (s.includes(selector) ? {} : null) });
const press = (over: Partial<QuickAddPress> = {}): QuickAddPress => ({
  key: 'q',
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  repeat: false,
  target: null,
  ...over,
});

describe('isQuickAddKey', () => {
  it('q alone opens it, on the page or an element outside a field', () => {
    expect(isQuickAddKey(press())).toBe(true);
    expect(isQuickAddKey(press({ target: { closest: () => null } as unknown as EventTarget }))).toBe(true);
  });

  it.each([
    ['another key', { key: 'w' }],
    ['Shift+Q', { key: 'Q' }],
    ['⌘Q', { metaKey: true }],
    ['Ctrl+Q', { ctrlKey: true }],
    ['Alt+Q', { altKey: true }],
    ['q held down', { repeat: true }],
  ])('%s does not', (_, over) => {
    expect(isQuickAddKey(press(over as Partial<QuickAddPress>))).toBe(false);
  });

  it.each(['input', 'textarea', 'select', '[contenteditable="true"]'])('q typed in %s is the field’s', (selector) => {
    expect(isQuickAddKey(press({ target: field(selector) as unknown as EventTarget }))).toBe(false);
  });
});

describe('startingProject', () => {
  const projects = [
    { id: 'a', missing: false },
    { id: 'gone', missing: true },
    { id: 'b', missing: false },
  ];

  it('the project it last added to, while listed and there', () => {
    expect(startingProject(projects, 'b', 'a')).toBe('b');
  });

  it('the project shown when the remembered one is gone, unlisted or none', () => {
    expect(startingProject(projects, 'gone', 'b')).toBe('b');
    expect(startingProject(projects, 'removed', 'b')).toBe('b');
    expect(startingProject(projects, '', 'b')).toBe('b');
  });

  it('the first one there when neither is', () => {
    expect(startingProject(projects, '', null)).toBe('a');
    expect(startingProject(projects, '', 'gone')).toBe('a');
  });

  it('none when no project can take an item', () => {
    expect(startingProject([], 'a', 'a')).toBeNull();
    expect(startingProject([{ id: 'gone', missing: true }], 'gone', 'gone')).toBeNull();
  });
});

// The app's system-wide shortcut, recorded in Settings and shown there (ATM-1173)
describe('shortcutOf', () => {
  const key = (code: string, over: Partial<ShortcutPress> = {}): ShortcutPress => ({
    code,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    ...over,
  });

  it('its modifiers in the app’s order, then the key by its place on the keyboard', () => {
    expect(shortcutOf(key('Space', { ctrlKey: true, altKey: true }))).toBe('Control+Alt+Space');
    expect(shortcutOf(key('KeyK', { shiftKey: true, metaKey: true, ctrlKey: true }))).toBe('Control+Shift+Super+KeyK');
    expect(shortcutOf(key('F5', { altKey: true }))).toBe('Alt+F5');
  });

  it('none while only modifiers are down', () => {
    for (const code of ['ControlLeft', 'AltRight', 'ShiftLeft', 'MetaLeft', 'OSRight']) {
      expect(shortcutOf(key(code, { ctrlKey: true }))).toBeNull();
    }
  });

  it('none for a key alone, or a press with no code', () => {
    expect(shortcutOf(key('KeyQ'))).toBeNull();
    expect(shortcutOf(key('', { ctrlKey: true }))).toBeNull();
  });
});

describe('shortcutLabel', () => {
  it.each([
    ['control+alt+Space', '⌃⌥Space', 'Ctrl+Alt+Space'],
    ['shift+control+KeyK', '⌃⇧K', 'Ctrl+Shift+K'],
    ['meta+Digit1', '⌘1', 'Super+1'],
    ['alt+ArrowUp', '⌥↑', 'Alt+↑'],
    ['control+Slash', '⌃/', 'Ctrl+/'],
    ['Control+Alt+Space', '⌃⌥Space', 'Ctrl+Alt+Space'],
  ])('%s reads %s on a Mac and %s elsewhere', (shortcut, mac, elsewhere) => {
    expect(shortcutLabel(shortcut, true)).toBe(mac);
    expect(shortcutLabel(shortcut, false)).toBe(elsewhere);
  });
});
