// A review page's keys on its Diffs tab (ATM-745, from ReviewPage): n / p the next and previous change, c / C the
// next and previous comment, ] / [ the next and previous file, v the file at the top viewed; and ⌘F (Ctrl+F) its own
// find (ATM-794). Which key does what is here; what each does is the page's.

/** What a key on the Diffs tab does; `keys`, the list of them (ATM-1142) */
export type DiffKey =
  | 'next-change'
  | 'previous-change'
  | 'next-comment'
  | 'previous-comment'
  | 'next-file'
  | 'previous-file'
  | 'viewed'
  | 'keys';

const DIFF_KEYS: Record<string, DiffKey> = {
  n: 'next-change',
  p: 'previous-change',
  c: 'next-comment',
  C: 'previous-comment',
  ']': 'next-file',
  '[': 'previous-file',
  v: 'viewed',
  '?': 'keys',
};

/** One row of the page's keys as `?` lists them (§11): the keys, as written for this machine, and what they do */
export interface KeyRow {
  keys: readonly string[];
  does: string;
}

/** The page's keys (§11), ⌘ written as Ctrl where the machine isn't a Mac */
export function pageKeys(mac: boolean): readonly KeyRow[] {
  const cmd = mac ? '⌘' : 'Ctrl+';
  const alt = mac ? '⌥' : 'Alt+';
  return [
    { keys: ['n', 'p'], does: 'The next and previous change' },
    { keys: ['c', 'Shift+C'], does: 'The next and previous thread' },
    { keys: [']', '['], does: 'The next and previous file' },
    { keys: ['v'], does: 'The file at the top viewed' },
    { keys: [`${cmd}F`], does: 'Find in the review' },
    { keys: [`${cmd}B`], does: 'The files sidebar, open or closed' },
    { keys: [`${cmd}${alt}B`], does: 'The threads sidebar, open or closed' },
    { keys: [`${cmd}+`, `${cmd}−`, `${cmd}0`], does: 'Zoom in, out, and back to 100%' },
    { keys: ['q'], does: 'Add to the inbox, on any page' },
    { keys: ['?'], does: 'This list' },
  ];
}

/** The key pressed on the Diffs tab, if it is one of the page's: never with ⌘, Ctrl or Alt, nor typed in a field */
export function diffKey(e: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'target'>): DiffKey | null {
  if (e.metaKey || e.ctrlKey || e.altKey) return null;
  const target = e.target as { closest?: (selector: string) => unknown } | null;
  if (typeof target?.closest === 'function' && target.closest('input, textarea, select, [contenteditable="true"]'))
    return null;
  return Object.hasOwn(DIFF_KEYS, e.key) ? DIFF_KEYS[e.key] : null;
}

/** A panel beside the diffs, each opened and closed by its toggle and its key (ATM-1139) */
export type Sidebar = 'files' | 'threads';

/** ⌘B (Ctrl+B) the files sidebar, ⌘⌥B (Ctrl+Alt+B) the threads sidebar, opened or closed (§11). By the key's place,
 * not its character: with ⌥ on a Mac, B types ∫ */
export function sidebarKey(
  e: Pick<KeyboardEvent, 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>,
): Sidebar | null {
  if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.code !== 'KeyB') return null;
  return e.altKey ? 'threads' : 'files';
}

/** ⌘F, or Ctrl+F: the diffs' own find, taken before the browser's and the menu's (ATM-1024) */
export function isFindKey(e: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>): boolean {
  return (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'f';
}
