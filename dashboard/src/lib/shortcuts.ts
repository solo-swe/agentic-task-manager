import type { KeyCombo, PlatformFamily, ShortcutChoice } from '$generated/api';
import { DEFAULT_SHORTCUTS } from '$generated/shortcuts';
import { modifiersLabel, shortcutLabel } from './api/menu';

/** An action atm gives a key by default (docs/keyboard-shortcuts-design.md §3.8) */
export type ShortcutName = (typeof DEFAULT_SHORTCUTS)[number]['action'];

/** The keys in force on this machine: each action's default for its platform family, or the user's change; none for
 * a key taken away. A `numbers` action's key is a pair of modifiers, the digit pressed with them */
export interface Keymap {
  mac: boolean;
  keys: Record<ShortcutName, KeyCombo | null>;
}

/** The platform family a machine is of: a Mac's, or Windows' and Linux's */
export function familyOf(mac: boolean): PlatformFamily {
  return mac ? 'mac' : 'others';
}

/** The keys in force: the defaults, with `changed`'s for this machine's platform family over them */
export function keymapOf(changed: readonly ShortcutChoice[], mac: boolean): Keymap {
  const family = familyOf(mac);
  const keys = Object.fromEntries(DEFAULT_SHORTCUTS.map((s) => [s.action, mac ? s.mac : s.others])) as Keymap['keys'];
  for (const choice of changed)
    if (choice.platform === family && Object.hasOwn(keys, choice.action))
      keys[choice.action as ShortcutName] = choice.key;
  return { mac, keys };
}

export type KeyPress = Pick<KeyboardEvent, 'key' | 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>;

interface ModifierSet {
  meta: boolean;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
}

function modifierSet(parts: readonly string[], mac: boolean): ModifierSet {
  const has = (...names: string[]) => parts.some((p) => names.includes(p));
  const cmdOrCtrl = has('CmdOrCtrl', 'CommandOrControl');
  return {
    meta: has('Cmd', 'Command', 'Super', 'Meta') || (mac && cmdOrCtrl),
    ctrl: has('Ctrl', 'Control') || (!mac && cmdOrCtrl),
    alt: has('Alt', 'Option'),
    shift: has('Shift'),
  };
}

const heldSet = (e: KeyPress): ModifierSet => ({
  meta: e.metaKey,
  ctrl: e.ctrlKey,
  alt: e.altKey,
  shift: e.shiftKey,
});

const sameSet = (a: ModifierSet, b: ModifierSet) =>
  a.meta === b.meta && a.ctrl === b.ctrl && a.alt === b.alt && a.shift === b.shift;

const PUNCTUATION: Record<string, readonly [string, string]> = {
  Slash: ['/', '?'],
  Comma: [',', '<'],
  Period: ['.', '>'],
  BracketLeft: ['[', '{'],
  BracketRight: [']', '}'],
  Semicolon: [';', ':'],
  Quote: ["'", '"'],
  Backquote: ['`', '~'],
  Backslash: ['\\', '|'],
  Minus: ['-', '_'],
  Equal: ['=', '+'],
};

/** Whether `e` presses `action`'s key in force: its modifiers exactly, and its key by the character it types, or by
 * its place on the keyboard where a modifier changes the character (a digit, or anything with ⌥). A punctuation mark
 * found by its character is the character whatever Shift took to type it, as keyboards differ (`?` is ⇧ß in German) */
export function pressed(e: KeyPress, map: Keymap, action: ShortcutName): boolean {
  const combo = map.keys[action];
  if (!combo) return false;
  const parts = combo.split('+');
  const key = parts.pop() ?? '';
  const set = modifierSet(parts, map.mac);
  const held = heldSet(e);
  const exactly = sameSet(held, set);
  if (/^[A-Z]$/.test(key)) return exactly && (e.key.toUpperCase() === key || (set.alt && e.code === `Key${key}`));
  const digit = /^(?:Digit)?([0-9])$/.exec(key);
  if (digit) return exactly && e.code === `Digit${digit[1]}`;
  const chars = PUNCTUATION[key];
  if (chars) {
    const typed = sameSet({ ...held, shift: set.shift }, set) && e.key === chars[set.shift ? 1 : 0];
    return typed || (exactly && set.alt && e.code === key);
  }
  return exactly && e.key === (key === 'Space' ? ' ' : key);
}

const MODIFIER_KEYS = new Set(['Meta', 'Control', 'Alt', 'Shift']);

/** Whether `e`, a modifier going down, leaves exactly `action`'s modifiers held (a `numbers` action's) */
export function modifiersHeld(
  e: Pick<KeyPress, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>,
  map: Keymap,
  action: ShortcutName,
): boolean {
  const combo = map.keys[action];
  if (!combo || !MODIFIER_KEYS.has(e.key)) return false;
  return sameSet(heldSet(e as KeyPress), modifierSet(combo.split('+'), map.mac));
}

/** The first digit a `numbers` action takes: 0 for the project switcher's (0 All projects, ATM-1414), 1 for the others */
export const firstNumber = (action: ShortcutName): 0 | 1 => (action === 'switcher_entries' ? 0 : 1);

/** The digit `e` presses with `action`'s modifiers (a `numbers` action's), from its first number to 9, by its place on
 * the keyboard as Shift changes the character; none for any other key */
export function numberPressed(
  e: Pick<KeyPress, 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>,
  map: Keymap,
  action: ShortcutName,
): number | null {
  const combo = map.keys[action];
  const digit = (firstNumber(action) === 0 ? /^Digit([0-9])$/ : /^Digit([1-9])$/).exec(e.code);
  if (!combo || !digit) return null;
  return sameSet(heldSet(e as KeyPress), modifierSet(combo.split('+'), map.mac)) ? Number(digit[1]) : null;
}

/** How `action`'s key in force reads in the list of keys: a page's key alone as it types (`q`, `?`, `]`), with Shift
 * as `Shift+C`, any other as the menus write it; none for a key taken away */
export function keyLabel(map: Keymap, action: ShortcutName): string | null {
  const combo = map.keys[action];
  if (!combo) return null;
  const parts = combo.split('+');
  const key = parts[parts.length - 1];
  const shift = parts.length === 2 && parts[0] === 'Shift';
  if (parts.length === 1 || shift) {
    if (/^[A-Z]$/.test(key)) return shift ? `Shift+${key}` : key.toLowerCase();
    const chars = PUNCTUATION[key];
    if (chars) return chars[shift ? 1 : 0];
  }
  return shortcutLabel(combo, map.mac);
}

/** How the digit `n` with `action`'s modifiers reads (`⌥⌘3`, `Ctrl+Shift+3`); none for a pair taken away */
export function numberLabel(map: Keymap, action: ShortcutName, n: number | string): string | null {
  const combo = map.keys[action];
  return combo ? shortcutLabel(`${combo}+${n}`, map.mac) : null;
}

/** `action`'s modifiers alone, as held (`⌥⌘`, `Ctrl+Shift`); none for a pair taken away */
export function heldLabel(map: Keymap, action: ShortcutName): string | null {
  const combo = map.keys[action];
  return combo ? modifiersLabel(combo, map.mac) : null;
}
