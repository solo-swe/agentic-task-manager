import { describe, expect, it } from 'vitest';
import { diffKey, isFindKey, pageKeys, sidebarKey } from '../../src/lib/reviews/keys';

// A review page's keys on its Diffs tab (lib/reviews/keys.ts): which key does what, and when a key is the page's at all

const press = (key: string, more: Partial<Parameters<typeof diffKey>[0]> = {}) => ({
  key,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  target: null,
  ...more,
});

/** An element a key was pressed in: one inside a field when `selector` matches it */
const inside = (field: string | null) => ({
  closest: (selector: string) => (field && selector.split(', ').includes(field) ? {} : null),
});

describe('a key on the Diffs tab', () => {
  it.each([
    ['n', 'next-change'],
    ['p', 'previous-change'],
    ['c', 'next-comment'],
    ['C', 'previous-comment'],
    [']', 'next-file'],
    ['[', 'previous-file'],
    ['v', 'viewed'],
    ['?', 'keys'],
  ] as const)('%s is %s', (key, action) => {
    expect(diffKey(press(key))).toBe(action);
  });

  it.each(['N', 'P', 'x', 'Enter', 'Escape', ' ', 'toString', 'constructor'])('%s is none of the page’s', (key) => {
    expect(diffKey(press(key))).toBeNull();
  });

  it.each([{ metaKey: true }, { ctrlKey: true }, { altKey: true }])(
    'is the page’s only without a modifier: %o',
    (modifier) => {
      expect(diffKey(press('n', modifier))).toBeNull();
    },
  );

  it.each(['input', 'textarea', 'select', '[contenteditable="true"]'])('typed in %s is the field’s', (field) => {
    expect(diffKey(press('n', { target: inside(field) as unknown as EventTarget }))).toBeNull();
  });

  it('pressed on the page, outside a field, is the page’s', () => {
    expect(diffKey(press('n', { target: inside(null) as unknown as EventTarget }))).toBe('next-change');
  });
});

describe('the keys as ? lists them (ATM-1142)', () => {
  it('names ⌘ and ⌥ on a Mac, Ctrl and Alt elsewhere; every key of the page is in it, ? too', () => {
    const keysOf = (mac: boolean) => pageKeys(mac).flatMap((row) => row.keys);
    expect(keysOf(true)).toEqual([
      'n',
      'p',
      'c',
      'Shift+C',
      ']',
      '[',
      'v',
      '⌘F',
      '⌘B',
      '⌘⌥B',
      '⌘+',
      '⌘−',
      '⌘0',
      'q',
      '?',
    ]);
    expect(keysOf(false)).toEqual(expect.arrayContaining(['Ctrl+F', 'Ctrl+B', 'Ctrl+Alt+B', 'Ctrl+0']));
    expect(keysOf(false).some((k) => k.includes('⌘') || k.includes('⌥'))).toBe(false);
  });
});

describe('the sidebars’ keys (ATM-1139)', () => {
  const sidebar = (code: string, more: Partial<Parameters<typeof sidebarKey>[0]> = {}) =>
    sidebarKey({ code, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...more });

  it.each([
    ['⌘B', { metaKey: true }, 'files'],
    ['Ctrl+B', { ctrlKey: true }, 'files'],
    ['⌘⌥B (typing ∫ on a Mac)', { metaKey: true, altKey: true }, 'threads'],
    ['Ctrl+Alt+B', { ctrlKey: true, altKey: true }, 'threads'],
  ] as const)('%s is the %s sidebar', (_, more, which) => {
    expect(sidebar('KeyB', more)).toBe(which);
  });

  it.each([
    ['B alone', 'KeyB', {}],
    ['⌥B alone', 'KeyB', { altKey: true }],
    ['⌘⇧B', 'KeyB', { metaKey: true, shiftKey: true }],
    ['⌘N', 'KeyN', { metaKey: true }],
  ] as const)('%s is neither', (_, code, more) => {
    expect(sidebar(code, more)).toBeNull();
  });
});

describe('the diffs’ find key', () => {
  const find = (key: string, more: Partial<Parameters<typeof isFindKey>[0]> = {}) =>
    isFindKey({ key, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...more });

  it.each([
    ['⌘F', 'f', { metaKey: true }],
    ['Ctrl+F', 'f', { ctrlKey: true }],
    ['⌘F with Caps Lock', 'F', { metaKey: true }],
  ] as const)('%s is it', (_, key, more) => {
    expect(find(key, more)).toBe(true);
  });

  it.each([
    ['F alone', 'f', {}],
    ['⌘⇧F', 'f', { metaKey: true, shiftKey: true }],
    ['⌘⌥F', 'f', { metaKey: true, altKey: true }],
    ['⌘G', 'g', { metaKey: true }],
  ] as const)('%s is not', (_, key, more) => {
    expect(find(key, more)).toBe(false);
  });
});
