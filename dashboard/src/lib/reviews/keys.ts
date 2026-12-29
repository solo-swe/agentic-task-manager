import { keyLabel, pressed, type KeyPress, type Keymap, type ShortcutName } from '../shortcuts';

/** What a key on the Diffs tab does (ATM-1142) */
export type DiffKey =
  'next-change' | 'previous-change' | 'next-comment' | 'previous-comment' | 'next-file' | 'previous-file' | 'viewed';

const DIFF_KEYS: readonly (readonly [ShortcutName, DiffKey])[] = [
  ['review_next_change', 'next-change'],
  ['review_previous_change', 'previous-change'],
  ['review_next_thread', 'next-comment'],
  ['review_previous_thread', 'previous-comment'],
  ['review_next_file', 'next-file'],
  ['review_previous_file', 'previous-file'],
  ['review_viewed', 'viewed'],
];

/** One row of the keys as `?` lists them (§11): the keys, as written for this machine, and what they do */
export interface KeyRow {
  keys: readonly string[];
  does: string;
}

const PAGE_ROWS: readonly (readonly [readonly ShortcutName[], string])[] = [
  [['review_next_change', 'review_previous_change'], 'The next and previous change'],
  [['review_next_thread', 'review_previous_thread'], 'The next and previous thread'],
  [['review_next_file', 'review_previous_file'], 'The next and previous file'],
  [['review_viewed'], 'The file at the top viewed'],
  [['review_find'], 'Find in the review'],
  [['review_post_comment'], 'Post the comment or reply being written'],
  [['review_files_sidebar'], 'The files sidebar, open or closed'],
  [['review_threads_sidebar'], 'The threads sidebar, open or closed'],
];

/** The review page's own keys in force (§11), the second part of `?`'s list: a key taken away left out, a row left
 * with none too */
export function pageKeys(map: Keymap): readonly KeyRow[] {
  const cmd = map.mac ? '⌘' : 'Ctrl+';
  const rows = PAGE_ROWS.flatMap(([actions, does]) => {
    const keys = actions.map((a) => keyLabel(map, a)).filter((k): k is string => k !== null);
    return keys.length ? [{ keys, does }] : [];
  });
  return [...rows, { keys: [`${cmd}+`, `${cmd}−`, `${cmd}0`], does: 'Zoom in, out, and back to 100%' }];
}

const inField = (target: EventTarget | null) => {
  const element = target as { closest?: (selector: string) => unknown } | null;
  return (
    typeof element?.closest === 'function' && !!element.closest('input, textarea, select, [contenteditable="true"]')
  );
};

/** The key pressed on the Diffs tab, if it is one of the page's keys in force: never typed in a field */
export function diffKey(e: KeyPress & Pick<KeyboardEvent, 'target'>, map: Keymap): DiffKey | null {
  if (inField(e.target)) return null;
  return DIFF_KEYS.find(([action]) => pressed(e, map, action))?.[1] ?? null;
}

/** A panel beside the diffs, each opened and closed by its toggle and its key (ATM-1139) */
export type Sidebar = 'files' | 'threads';

/** The files sidebar's key in force (⌘B, Ctrl+B by default) or the threads sidebar's (⌥⌘B, Ctrl+Alt+B), opened or
 * closed (§11) */
export function sidebarKey(e: KeyPress, map: Keymap): Sidebar | null {
  if (pressed(e, map, 'review_files_sidebar')) return 'files';
  if (pressed(e, map, 'review_threads_sidebar')) return 'threads';
  return null;
}

/** The key that posts the comment or reply being written (⌘Enter, Ctrl+Enter by default; ATM-1424), as its button
 * does; Enter alone adds a line */
export function postsComment(e: KeyPress, map: Keymap): boolean {
  return pressed(e, map, 'review_post_comment');
}

/** The review's find key in force (⌘F, or Ctrl+F): the diffs' own find, taken before the browser's and the menu's
 * (ATM-1024) */
export function isFindKey(e: KeyPress, map: Keymap): boolean {
  return pressed(e, map, 'review_find');
}
