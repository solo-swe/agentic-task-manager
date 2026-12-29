import { describe, expect, it } from 'vitest';
import { diffKey, isFindKey, pageKeys, postsComment, sidebarKey } from '../../src/lib/reviews/keys';
import { keymapOf, type KeyPress } from '../../src/lib/shortcuts';

const MAC = keymapOf([], true);
const OTHERS = keymapOf([], false);

const press = (key: string, more: Partial<Parameters<typeof diffKey>[0]> = {}) => ({
  key,
  code: '',
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: /^[A-Z?{}]$/.test(key),
  target: null,
  ...more,
});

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
  ] as const)('%s is %s', (key, action) => {
    expect(diffKey(press(key), MAC)).toBe(action);
    expect(diffKey(press(key), OTHERS)).toBe(action);
  });

  it.each(['N', 'P', 'x', 'Enter', 'Escape', ' ', '?', '}', 'toString', 'constructor'])(
    '%s is none of the page’s',
    (key) => {
      expect(diffKey(press(key), MAC)).toBeNull();
    },
  );

  it.each([{ metaKey: true }, { ctrlKey: true }, { altKey: true }])(
    'is the page’s only without a modifier: %o',
    (modifier) => {
      expect(diffKey(press('n', modifier), MAC)).toBeNull();
    },
  );

  it.each(['input', 'textarea', 'select', '[contenteditable="true"]'])('typed in %s is the field’s', (field) => {
    expect(diffKey(press('n', { target: inside(field) as unknown as EventTarget }), MAC)).toBeNull();
  });

  it('pressed on the page, outside a field, is the page’s', () => {
    expect(diffKey(press('n', { target: inside(null) as unknown as EventTarget }), MAC)).toBe('next-change');
  });

  it('a changed key is its action’s, the default no longer; one taken away does nothing', () => {
    const map = keymapOf(
      [
        { action: 'review_next_change', platform: 'mac', key: 'J' },
        { action: 'review_viewed', platform: 'mac', key: null },
      ],
      true,
    );
    expect(diffKey(press('j'), map)).toBe('next-change');
    expect(diffKey(press('n'), map)).toBeNull();
    expect(diffKey(press('v'), map)).toBeNull();
    expect(diffKey(press('p'), map)).toBe('previous-change');
  });
});

describe('the review page’s keys as ? lists them (ATM-1142, ATM-1322)', () => {
  const keysOf = (map = MAC) => pageKeys(map).flatMap((row) => row.keys);

  it('names ⌘ and ⌥ on a Mac, Ctrl and Alt elsewhere; every key of the page is in it, those of every page in the app’s part', () => {
    expect(keysOf()).toEqual(['n', 'p', 'c', 'Shift+C', ']', '[', 'v', '⌘F', '⌘Enter', '⌘B', '⌥⌘B', '⌘+', '⌘−', '⌘0']);
    expect(keysOf(OTHERS)).toEqual(expect.arrayContaining(['Ctrl+F', 'Ctrl+B', 'Ctrl+Alt+B', 'Ctrl+0']));
    expect(keysOf(OTHERS).some((k) => k.includes('⌘') || k.includes('⌥'))).toBe(false);
  });

  it('the keys in force: a changed one as set, one taken away left out, a row left with none too', () => {
    const map = keymapOf(
      [
        { action: 'review_previous_change', platform: 'mac', key: 'Shift+N' },
        { action: 'review_viewed', platform: 'mac', key: null },
        { action: 'review_find', platform: 'mac', key: 'Alt+CmdOrCtrl+F' },
      ],
      true,
    );
    expect(pageKeys(map).map((r) => r.keys.join(' '))).toEqual([
      'n Shift+N',
      'c Shift+C',
      '] [',
      '⌥⌘F',
      '⌘Enter',
      '⌘B',
      '⌥⌘B',
      '⌘+ ⌘− ⌘0',
    ]);
  });
});

describe('the key that posts a comment (ATM-1424)', () => {
  const post = (map: typeof MAC, more: Partial<KeyPress> = {}) =>
    postsComment(
      { key: 'Enter', code: 'Enter', metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...more },
      map,
    );

  it('⌘Enter on a Mac, Ctrl+Enter elsewhere', () => {
    expect(post(MAC, { metaKey: true })).toBe(true);
    expect(post(OTHERS, { ctrlKey: true })).toBe(true);
  });

  it.each([
    ['Enter alone, a new line', MAC, {}],
    ['Shift+Enter', MAC, { shiftKey: true }],
    ['Ctrl+Enter on a Mac', MAC, { ctrlKey: true }],
    ['⌘Enter elsewhere', OTHERS, { metaKey: true }],
    ['⌘⇧Enter', MAC, { metaKey: true, shiftKey: true }],
  ] as const)('%s: no', (_, map, more) => {
    expect(post(map, more)).toBe(false);
  });

  it('its key as changed posts; taken away, nothing does', () => {
    const map = keymapOf([{ action: 'review_post_comment', platform: 'mac', key: 'Alt+Enter' }], true);
    expect(post(map, { altKey: true })).toBe(true);
    expect(post(map, { metaKey: true })).toBe(false);
    const none = keymapOf([{ action: 'review_post_comment', platform: 'mac', key: null }], true);
    expect(post(none, { metaKey: true })).toBe(false);
    expect(pageKeys(none).some((r) => r.does.startsWith('Post'))).toBe(false);
  });
});

describe('the sidebars’ keys (ATM-1139)', () => {
  const sidebar = (map: typeof MAC, key: string, code: string, more: Partial<KeyPress> = {}) =>
    sidebarKey({ key, code, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...more }, map);

  it.each([
    ['⌘B', MAC, 'b', { metaKey: true }, 'files'],
    ['Ctrl+B', OTHERS, 'b', { ctrlKey: true }, 'files'],
    ['⌥⌘B (typing ∫ on a Mac)', MAC, '∫', { metaKey: true, altKey: true }, 'threads'],
    ['Ctrl+Alt+B', OTHERS, 'b', { ctrlKey: true, altKey: true }, 'threads'],
  ] as const)('%s is the %s sidebar', (_, map, key, more, which) => {
    expect(sidebar(map, key, 'KeyB', more)).toBe(which);
  });

  it.each([
    ['B alone', 'b', 'KeyB', {}],
    ['⌥B alone', '∫', 'KeyB', { altKey: true }],
    ['⌘⇧B', 'B', 'KeyB', { metaKey: true, shiftKey: true }],
    ['⌘N', 'n', 'KeyN', { metaKey: true }],
    ['Ctrl+B on a Mac', 'b', 'KeyB', { ctrlKey: true }],
  ] as const)('%s is neither', (_, key, code, more) => {
    expect(sidebar(MAC, key, code, more)).toBeNull();
  });

  it('a changed key opens its sidebar; one taken away, nothing', () => {
    const map = keymapOf(
      [
        { action: 'review_files_sidebar', platform: 'others', key: 'Alt+CmdOrCtrl+E' },
        { action: 'review_threads_sidebar', platform: 'others', key: null },
      ],
      false,
    );
    expect(sidebar(map, 'e', 'KeyE', { ctrlKey: true, altKey: true })).toBe('files');
    expect(sidebar(map, 'b', 'KeyB', { ctrlKey: true })).toBeNull();
    expect(sidebar(map, 'b', 'KeyB', { ctrlKey: true, altKey: true })).toBeNull();
  });
});

describe('the diffs’ find key', () => {
  const find = (map: typeof MAC, key: string, more: Partial<KeyPress> = {}) =>
    isFindKey({ key, code: '', metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...more }, map);

  it.each([
    ['⌘F', MAC, 'f', { metaKey: true }],
    ['Ctrl+F', OTHERS, 'f', { ctrlKey: true }],
    ['⌘F with Caps Lock', MAC, 'F', { metaKey: true }],
  ] as const)('%s is it', (_, map, key, more) => {
    expect(find(map, key, more)).toBe(true);
  });

  it.each([
    ['F alone', 'f', {}],
    ['⌘⇧F', 'f', { metaKey: true, shiftKey: true }],
    ['⌘⌥F', 'f', { metaKey: true, altKey: true }],
    ['⌘G', 'g', { metaKey: true }],
  ] as const)('%s is not', (_, key, more) => {
    expect(find(MAC, key, more)).toBe(false);
  });

  it('its key as changed is it; taken away, the browser keeps ⌘F', () => {
    expect(
      find(keymapOf([{ action: 'review_find', platform: 'mac', key: 'CmdOrCtrl+G' }], true), 'g', { metaKey: true }),
    ).toBe(true);
    expect(find(keymapOf([{ action: 'review_find', platform: 'mac', key: null }], true), 'f', { metaKey: true })).toBe(
      false,
    );
  });
});
