import { describe, expect, it } from 'vitest';
import {
  addedItemAddress,
  addedItemId,
  isMoreKey,
  isQuickAddKey,
  shortcutLabel,
  shortcutOf,
  startingProject,
  type QuickAddPress,
  type ShortcutPress,
} from '../../src/lib/quick-add';
import { keymapOf } from '../../src/lib/shortcuts';

const field = (selector: string) => ({ closest: (s: string) => (s.includes(selector) ? {} : null) });
const press = (over: Partial<QuickAddPress> = {}): QuickAddPress => ({
  key: 'q',
  code: 'KeyQ',
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  repeat: false,
  target: null,
  ...over,
});
const MAC = keymapOf([], true);

describe('isQuickAddKey', () => {
  it('q alone opens it, on the page or an element outside a field; with Caps Lock too', () => {
    expect(isQuickAddKey(press(), MAC)).toBe(true);
    expect(isQuickAddKey(press({ target: { closest: () => null } as unknown as EventTarget }), MAC)).toBe(true);
    expect(isQuickAddKey(press({ key: 'Q' }), keymapOf([], false))).toBe(true);
  });

  it.each([
    ['another key', { key: 'w', code: 'KeyW' }],
    ['Shift+Q', { key: 'Q', shiftKey: true }],
    ['⌘Q', { metaKey: true }],
    ['Ctrl+Q', { ctrlKey: true }],
    ['Alt+Q', { altKey: true }],
    ['q held down', { repeat: true }],
  ])('%s does not', (_, over) => {
    expect(isQuickAddKey(press(over as Partial<QuickAddPress>), MAC)).toBe(false);
  });

  it.each(['input', 'textarea', 'select', '[contenteditable="true"]'])('q typed in %s is the field’s', (selector) => {
    expect(isQuickAddKey(press({ target: field(selector) as unknown as EventTarget }), MAC)).toBe(false);
  });

  it('its key as changed opens it, q no longer; taken away, nothing does', () => {
    const map = keymapOf([{ action: 'add_to_inbox', platform: 'mac', key: 'Shift+A' }], true);
    expect(isQuickAddKey(press({ key: 'A', code: 'KeyA', shiftKey: true }), map)).toBe(true);
    expect(isQuickAddKey(press(), map)).toBe(false);
    expect(isQuickAddKey(press(), keymapOf([{ action: 'add_to_inbox', platform: 'mac', key: null }], true))).toBe(
      false,
    );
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

describe('More… (ATM-1269)', () => {
  const key = (over: Partial<KeyboardEvent> = {}) => ({
    key: 'Enter',
    metaKey: false,
    ctrlKey: false,
    isComposing: false,
    ...over,
  });

  it('⌘Enter or Ctrl+Enter asks for it; Enter alone, another key, or a key while composing doesn’t', () => {
    expect(isMoreKey(key({ metaKey: true }))).toBe(true);
    expect(isMoreKey(key({ ctrlKey: true }))).toBe(true);
    expect(isMoreKey(key())).toBe(false);
    expect(isMoreKey(key({ key: 'a', metaKey: true }))).toBe(false);
    expect(isMoreKey(key({ metaKey: true, isComposing: true }))).toBe(false);
  });

  it('the added item’s ID, as atm’s answer gives it; none without one', () => {
    expect(addedItemId({ item: { id: 'u7', number: 7, key: 'ATM-IN-7' } })).toBe('u7');
    expect(addedItemId({ item: { id: '', key: 'ATM-IN-7' } })).toBeNull();
    expect(addedItemId({ item: { key: 'ATM-IN-7' } })).toBeNull();
    expect(addedItemId({})).toBeNull();
  });

  it('it opens over its project’s Inbox page, in the workspace shown', () => {
    expect(addedItemAddress('/projects/a/kanban', 'b', 'B-IN-2')).toBe('/projects/b/inbox?task=B-IN-2');
    expect(addedItemAddress('/w/work/projects', 'b', 'IN-2')).toBe('/w/work/projects/b/inbox?task=IN-2');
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
