import type { KeyCombo, ShortcutChoice } from '$generated/api';
import { DEFAULT_SHORTCUTS } from '$generated/shortcuts';
import { familyOf, firstNumber, type KeyPress, type Keymap, type ShortcutName } from './shortcuts';

type Scope = (typeof DEFAULT_SHORTCUTS)[number]['scope'];

/** A row of Settings ▸ Keys: an action, what it does, and the group it is listed under */
export interface KeyRowSetting {
  action: ShortcutName;
  does: string;
  group: string;
  scope: Scope;
}

const DOES: Record<ShortcutName, string> = {
  settings: 'Settings',
  new_tab: 'New Tab',
  new_window: 'New Window',
  close_tab: 'Close Tab',
  reopen_closed_tab: 'Reopen Closed Tab',
  copy_link: 'Copy Link to This Page',
  find: 'Find',
  toggle_sidebar: 'Show Sidebar',
  toggle_filters: 'Show Filters',
  reload: 'Reload',
  back: 'Back',
  forward: 'Forward',
  overview: 'Projects Overview',
  next_tab: 'Next Tab',
  previous_tab: 'Previous Tab',
  help: 'atm Help',
  sidebar_entries: 'The sidebar’s entries, or the zoom shell’s tabs, with 1 to 9',
  project_tabs: 'The project’s tabs, with 1 to 9',
  switcher_entries: 'The project switcher’s entries, with 0 to 9 (the zoom shell)',
  show_keys: 'The list of keys',
  add_to_inbox: 'Add to the inbox',
  level_up: 'One level up (the zoom shell)',
  review_next_change: 'The next change',
  review_previous_change: 'The previous change',
  review_next_thread: 'The next thread',
  review_previous_thread: 'The previous thread',
  review_next_file: 'The next file',
  review_previous_file: 'The previous file',
  review_viewed: 'The file at the top viewed',
  review_find: 'Find in the review',
  review_post_comment: 'Post the comment or reply being written',
  review_files_sidebar: 'The files sidebar, open or closed',
  review_threads_sidebar: 'The threads sidebar, open or closed',
};

const MENU_GROUPS: Partial<Record<ShortcutName, string>> = {
  new_tab: 'File',
  new_window: 'File',
  close_tab: 'File',
  reopen_closed_tab: 'File',
  copy_link: 'File',
  find: 'Edit',
  toggle_sidebar: 'View',
  toggle_filters: 'View',
  reload: 'View',
  back: 'Go',
  forward: 'Go',
  overview: 'Go',
  next_tab: 'Window',
  previous_tab: 'Window',
  help: 'Help',
};

function groupOf(action: ShortcutName, scope: Scope, mac: boolean): string {
  if (action === 'settings') return mac ? 'atm' : 'File';
  if (scope === 'numbers') return 'Numbers';
  if (scope === 'page') return action.startsWith('review_') ? 'On a code review' : 'On every page';
  return MENU_GROUPS[action] ?? 'Other';
}

/** Every action that has a key, as Settings ▸ Keys lists them: grouped as the menus are, then the numbers and the
 * pages' own */
export function keyRows(mac: boolean): KeyRowSetting[] {
  return DEFAULT_SHORTCUTS.map((s) => ({
    action: s.action,
    does: DOES[s.action],
    group: groupOf(s.action, s.scope, mac),
    scope: s.scope,
  }));
}

const KEY_CODES = new Set([
  'Comma',
  'Period',
  'Slash',
  'Backslash',
  'Semicolon',
  'Quote',
  'BracketLeft',
  'BracketRight',
  'Minus',
  'Equal',
  'Backquote',
  'ArrowLeft',
  'ArrowRight',
  'ArrowUp',
  'ArrowDown',
  'Tab',
  'Enter',
  'Escape',
  'Space',
  'Backspace',
  'Delete',
  'Home',
  'End',
  'PageUp',
  'PageDown',
]);

function keyOfCode(code: string): string | null {
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1];
  if (/^Digit[0-9]$/.test(code) || /^F([1-9]|1[0-9]|2[0-4])$/.test(code) || KEY_CODES.has(code)) return code;
  return null;
}

function modifierParts(e: KeyPress, mac: boolean): string[] {
  return [
    (mac ? e.ctrlKey : e.metaKey) && (mac ? 'Ctrl' : 'Super'),
    e.altKey && 'Alt',
    e.shiftKey && 'Shift',
    (mac ? e.metaKey : e.ctrlKey) && 'CmdOrCtrl',
  ].filter((m): m is string => !!m);
}

/** The key a press records for an action of `scope`: its modifiers then the key by its place on the keyboard; for the
 * numbers their modifiers alone, recorded as a digit is pressed with them. None while only modifiers are down, or for
 * a key atm can't name */
export function recordedKey(e: KeyPress, mac: boolean, scope: Scope): KeyCombo | null {
  const modifiers = modifierParts(e, mac);
  if (scope === 'numbers') return /^Digit[1-9]$/.test(e.code) && modifiers.length ? modifiers.join('+') : null;
  const key = keyOfCode(e.code);
  return key ? [...modifiers, key].join('+') : null;
}

interface ComboParts {
  modifiers: string;
  key: string;
}

const MODIFIER_ORDER = ['Ctrl', 'Super', 'Alt', 'Shift', 'CmdOrCtrl'];

function partsOf(combo: KeyCombo, mac: boolean): ComboParts {
  const parts = combo.split('+').map((p) => {
    if (p === 'Control') return 'Ctrl';
    if (p === 'Ctrl' && !mac) return 'CmdOrCtrl';
    if ((p === 'Super' || p === 'Cmd' || p === 'Command') && mac) return 'CmdOrCtrl';
    return p;
  });
  const isModifier = (p: string) => MODIFIER_ORDER.includes(p);
  const key = isModifier(parts[parts.length - 1]) ? '' : (parts.pop() ?? '');
  const modifiers = MODIFIER_ORDER.filter((m) => parts.includes(m)).join('+');
  return { modifiers, key: key.replace(/^([0-9])$/, 'Digit$1') };
}

const has = (p: ComboParts, ...modifiers: string[]) => {
  const held = p.modifiers ? p.modifiers.split('+') : [];
  return modifiers.every((m) => held.includes(m)) && held.length === modifiers.length;
};

function combosOf(combo: KeyCombo, action: ShortcutName, mac: boolean): ComboParts[] {
  const p = partsOf(combo, mac);
  if (scopeOf(action) !== 'numbers') return [p];
  const digits = Array.from({ length: 10 - firstNumber(action) }, (_, at) => firstNumber(action) + at);
  return digits.map((n) => ({ modifiers: p.modifiers, key: `Digit${n}` }));
}

const sameCombo = (a: ComboParts, b: ComboParts) => a.modifiers === b.modifiers && a.key === b.key;

const SYSTEM_MAC: readonly ComboParts[] = [
  { modifiers: 'Shift+CmdOrCtrl', key: 'Digit3' },
  { modifiers: 'Shift+CmdOrCtrl', key: 'Digit4' },
  { modifiers: 'Shift+CmdOrCtrl', key: 'Digit5' },
  { modifiers: 'CmdOrCtrl', key: 'Q' },
  { modifiers: 'CmdOrCtrl', key: 'Tab' },
  { modifiers: 'Ctrl+CmdOrCtrl', key: 'Q' },
];

const SYSTEM_OTHERS: readonly ComboParts[] = [
  { modifiers: 'Alt+CmdOrCtrl', key: 'Delete' },
  { modifiers: 'Alt', key: 'F4' },
  { modifiers: 'Alt', key: 'Tab' },
];

const PAGE_NEEDS = new Set(['Escape', 'Enter', 'Tab', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown']);

/** Why a key can't be set, as Settings says it: another action has it (it can be moved here), the system takes it, the
 * page needs it, or it is the menus' or AltGr's on Windows and Linux */
export type KeyRefusal =
  | { kind: 'taken'; by: ShortcutName }
  | { kind: 'system' }
  | { kind: 'page' }
  | { kind: 'mnemonic' }
  | { kind: 'altgr' };

const isReviewKey = (action: ShortcutName) => action.startsWith('review_');
const scopeOf = (action: ShortcutName): Scope => DEFAULT_SHORTCUTS.find((s) => s.action === action)!.scope;

const OF_ONE_LAYOUT = new Set<ShortcutName>(['sidebar_entries', 'switcher_entries']);

function shareKeys(a: ShortcutName, b: ShortcutName): boolean {
  const menu = (x: ShortcutName) => scopeOf(x) === 'menu';
  if (OF_ONE_LAYOUT.has(a) && OF_ONE_LAYOUT.has(b)) return false;
  return !((isReviewKey(a) && menu(b)) || (menu(a) && isReviewKey(b)));
}

/** Why `combo` can't be `action`'s key with the keys `map` has in force; none when it can. A code review's keys take
 * theirs before the menus' on its page (ATM-1024), so only they may share one with a menu item. The sidebar's numbers
 * and the project switcher's never are in force together, one the sidebar's layout's and one the zoom shell's, so they
 * share theirs (Hakan, CR-651) */
export function refusalOf(combo: KeyCombo, action: ShortcutName, map: Keymap): KeyRefusal | null {
  const mac = map.mac;
  const scope = scopeOf(action);
  const wanted = combosOf(combo, action, mac);
  const p = wanted[0];
  const system = mac ? SYSTEM_MAC : SYSTEM_OTHERS;
  if (wanted.some((w) => system.some((s) => sameCombo(w, s))) || (!mac && p.modifiers.split('+').includes('Super')))
    return { kind: 'system' };
  if (scope !== 'numbers' && !p.modifiers && PAGE_NEEDS.has(p.key)) return { kind: 'page' };
  const letterOrDigit = /^([A-Z]|Digit[0-9])$/.test(p.key) || scope === 'numbers';
  if (!mac && letterOrDigit && has(p, 'Alt')) return { kind: 'mnemonic' };
  if (!mac && letterOrDigit && p.modifiers.includes('Alt') && p.modifiers.includes('CmdOrCtrl'))
    return { kind: 'altgr' };
  for (const [other, key] of Object.entries(map.keys) as [ShortcutName, KeyCombo | null][]) {
    if (other === action || !key || !shareKeys(action, other)) continue;
    const theirs = combosOf(key, other, mac);
    if (wanted.some((w) => theirs.some((t) => sameCombo(w, t)))) return { kind: 'taken', by: other };
  }
  return null;
}

const BROWSER_TAKES: readonly ComboParts[] = [
  ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => ({ modifiers: 'CmdOrCtrl', key: `Digit${n}` })),
  { modifiers: 'CmdOrCtrl', key: 'W' },
  { modifiers: 'CmdOrCtrl', key: 'T' },
  { modifiers: 'Shift+CmdOrCtrl', key: 'T' },
  { modifiers: 'CmdOrCtrl', key: 'N' },
  { modifiers: 'CmdOrCtrl', key: 'L' },
];

/** Whether a browser takes `combo` before the page (§1): such a key acts in the app only */
export function browserTakes(combo: KeyCombo, action: ShortcutName, mac: boolean): boolean {
  const others = mac
    ? []
    : [
        { modifiers: 'CmdOrCtrl', key: 'Tab' },
        { modifiers: 'Shift+CmdOrCtrl', key: 'Tab' },
      ];
  const macTabs = mac
    ? [
        { modifiers: 'Ctrl', key: 'Tab' },
        { modifiers: 'Ctrl+Shift', key: 'Tab' },
      ]
    : [];
  const taken = [...BROWSER_TAKES, ...others, ...macTabs];
  return combosOf(combo, action, mac).some((c) => taken.some((t) => sameCombo(c, t)));
}

function withChoice(keys: readonly ShortcutChoice[], choice: ShortcutChoice): ShortcutChoice[] {
  const rest = keys.filter((k) => !(k.action === choice.action && k.platform === choice.platform));
  const fallback = DEFAULT_SHORTCUTS.find((s) => s.action === choice.action);
  const byDefault = fallback && (choice.platform === 'mac' ? fallback.mac : fallback.others) === choice.key;
  return byDefault ? rest : [...rest, choice];
}

/** The user's keys with `action` on `combo` on this machine's family (none takes its key away); one set back to its
 * default is no longer kept */
export function withKey(
  keys: readonly ShortcutChoice[],
  action: ShortcutName,
  combo: KeyCombo | null,
  mac: boolean,
): ShortcutChoice[] {
  return withChoice(keys, { action, platform: familyOf(mac), key: combo });
}

/** `withKey`, the action that had `combo` left without one: the refusal's Move it here */
export function withKeyMoved(
  keys: readonly ShortcutChoice[],
  action: ShortcutName,
  combo: KeyCombo,
  from: ShortcutName,
  mac: boolean,
): ShortcutChoice[] {
  return withKey(withKey(keys, from, null, mac), action, combo, mac);
}

/** The user's keys with `action`'s, or every action's with none named, back to the default on this machine's family;
 * the other family's kept */
export function withDefaultKeys(
  keys: readonly ShortcutChoice[],
  mac: boolean,
  action: ShortcutName | null = null,
): ShortcutChoice[] {
  const family = familyOf(mac);
  return keys.filter((k) => k.platform !== family || (action !== null && k.action !== action));
}
