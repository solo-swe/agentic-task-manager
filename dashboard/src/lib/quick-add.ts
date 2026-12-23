// The quick add (ATM-1173, docs/inbox-as-tasks-design.md §5.1): a key opens a small dialog on any page to jot an item
// down in a project's inbox. Which key, and which project it opens on, are here; the dialog is
// inbox/QuickAdd.svelte.

/** A key pressed, as a keydown says it */
export type QuickAddPress = Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'repeat' | 'target'>;

/** `q` opens it (Todoist's quick add key; no shortcut of atm's used it): alone, never held down, nor typed in a field */
export function isQuickAddKey(e: QuickAddPress): boolean {
  if (e.key !== 'q' || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return false;
  const target = e.target as { closest?: (selector: string) => unknown } | null;
  return !(
    typeof target?.closest === 'function' && target.closest('input, textarea, select, [contenteditable="true"]')
  );
}

/** A project the picker lists: its id, and whether its folder is gone */
export interface QuickAddProject {
  id: string;
  missing: boolean;
}

/** The project it opens on: the one it last added to, while it is listed and there; else the project shown; else the
 * first one listed that is there. None when no project can take an item. */
export function startingProject(
  projects: readonly QuickAddProject[],
  remembered: string,
  shown: string | null,
): string | null {
  const there = projects.filter((p) => !p.missing);
  const listed = (id: string | null) => (id && there.some((p) => p.id === id) ? id : null);
  return listed(remembered) ?? listed(shown) ?? there[0]?.id ?? null;
}

/** A key pressed while Settings records the app's system-wide shortcut */
export type ShortcutPress = Pick<KeyboardEvent, 'code' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>;

/** The keys that are only modifiers: pressed alone, the shortcut isn't finished */
const MODIFIER_CODES = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/;

/** The shortcut a press records, as the app reads it (`Control+Alt+Space`: its modifiers, then the key by its place
 * on the keyboard); none while only modifiers are down, or with none down (a key alone would be taken from every
 * other app) */
export function shortcutOf(e: ShortcutPress): string | null {
  if (!e.code || MODIFIER_CODES.test(e.code)) return null;
  const mods = [e.ctrlKey && 'Control', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super'].filter(
    (m): m is string => !!m,
  );
  return mods.length ? [...mods, e.code].join('+') : null;
}

const KEY_NAMES: Record<string, string> = {
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  Backquote: '`',
  Backslash: '\\',
  BracketLeft: '[',
  BracketRight: ']',
  Comma: ',',
  Equal: '=',
  Minus: '-',
  Period: '.',
  Quote: "'",
  Semicolon: ';',
  Slash: '/',
};

/** A shortcut as the app gives it (`shift+control+KeyK`), as people read it: `⌃⇧K` on a Mac, `Ctrl+Shift+K` elsewhere */
export function shortcutLabel(shortcut: string, mac: boolean): string {
  const parts = shortcut.split('+').map((p) => p.trim());
  const key = parts.pop() ?? '';
  const has = (...names: string[]) => parts.some((p) => names.includes(p.toLowerCase()));
  const mods = mac
    ? [
        has('control', 'ctrl') && '⌃',
        has('alt', 'option') && '⌥',
        has('shift') && '⇧',
        has('super', 'meta', 'cmd', 'command') && '⌘',
      ]
    : [has('control', 'ctrl') && 'Ctrl', has('alt') && 'Alt', has('shift') && 'Shift', has('super', 'meta') && 'Super'];
  const name = KEY_NAMES[key] ?? key.replace(/^(Key|Digit)(.)$/, '$2');
  return [...mods.filter((m): m is string => !!m), name].join(mac ? '' : '+');
}
