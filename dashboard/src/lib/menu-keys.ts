import type { MenuAction, MenuDef, MenuEntry } from './api/menu';

/** A shortcut of the menu's: its key by its place on the keyboard (`KeyboardEvent.code`, as Tauri reads an
 * accelerator, so a layout's letters don't move it), the modifiers it is pressed with, and the item's action */
export interface MenuShortcut {
  code: string;
  ctrl: boolean;
  alt: boolean;
  shift: boolean;
  meta: boolean;
  action: MenuAction;
}

/** A key pressed, as a keydown says it */
export type PressedKey = Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey' | 'repeat'>;

const MODIFIERS: Record<string, 'ctrl' | 'alt' | 'shift' | 'meta'> = {
  cmdorctrl: 'ctrl',
  commandorcontrol: 'ctrl',
  ctrl: 'ctrl',
  control: 'ctrl',
  alt: 'alt',
  option: 'alt',
  shift: 'shift',
  super: 'meta',
  meta: 'meta',
  cmd: 'meta',
  command: 'meta',
};

function codeOf(key: string): string | null {
  if (/^[a-z]$/i.test(key)) return `Key${key.toUpperCase()}`;
  if (/^[0-9]$/.test(key)) return `Digit${key}`;
  return /^[A-Z][A-Za-z0-9]*$/.test(key) ? key : null;
}

/** `accelerator` (`CmdOrCtrl+Shift+T`) read for `action`; none when a part of it isn't one Tauri names */
export function shortcutOf(accelerator: string, action: MenuAction): MenuShortcut | null {
  const parts = accelerator.split('+');
  const code = codeOf(parts.pop() ?? '');
  if (!code) return null;
  const shortcut: MenuShortcut = { code, ctrl: false, alt: false, shift: false, meta: false, action };
  for (const part of parts) {
    const modifier = MODIFIERS[part.toLowerCase()];
    if (!modifier) return null;
    shortcut[modifier] = true;
  }
  return shortcut;
}

/** Every shortcut of `menus`' items, a submenu's too */
export function menuShortcuts(menus: readonly MenuDef[]): MenuShortcut[] {
  const found: MenuShortcut[] = [];
  const walk = (entries: readonly MenuEntry[]) => {
    for (const entry of entries) {
      if (entry.type === 'submenu') walk(entry.entries);
      else if (entry.type === 'item' && entry.accelerator) {
        const shortcut = shortcutOf(entry.accelerator, entry.action);
        if (shortcut) found.push(shortcut);
      }
    }
  };
  for (const menu of menus) walk(menu.entries);
  return found;
}

const TAB_ALIASES: { code: string; kind: MenuAction['kind'] }[] = [
  { code: 'F4', kind: 'close_tab' },
  { code: 'PageDown', kind: 'next_tab' },
  { code: 'PageUp', kind: 'previous_tab' },
];

/** Windows' and Linux's other keys for the tab items, beside the menus' own (docs/keyboard-shortcuts-design.md §3.7):
 * Ctrl+F4 closes the tab, Ctrl+PageDown and Ctrl+PageUp step through them; each only for an item `shortcuts` has */
export function tabAliases(shortcuts: readonly MenuShortcut[]): MenuShortcut[] {
  return TAB_ALIASES.flatMap(({ code, kind }) => {
    const item = shortcuts.find((s) => s.action.kind === kind);
    return item ? [{ code, ctrl: true, alt: false, shift: false, meta: false, action: item.action }] : [];
  });
}

const REPEATING = new Set<MenuAction['kind']>(['next_tab', 'previous_tab', 'back', 'forward']);

function fieldEdits(shortcut: MenuShortcut): boolean {
  if (shortcut.alt || shortcut.meta) return false;
  if (shortcut.ctrl && ['KeyA', 'KeyC', 'KeyV', 'KeyX', 'KeyY', 'KeyZ'].includes(shortcut.code)) return true;
  return ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'Backspace', 'Delete'].includes(
    shortcut.code,
  );
}

/** The action `key` runs, of `shortcuts`: the one pressed with exactly its modifiers. None for a key held down (but
 * stepping), and, `inField` (a field you type in has the focus), for a key the field edits with. */
export function actionForKey(key: PressedKey, shortcuts: readonly MenuShortcut[], inField: boolean): MenuAction | null {
  const shortcut = shortcuts.find(
    (s) =>
      s.code === key.code &&
      s.ctrl === key.ctrlKey &&
      s.alt === key.altKey &&
      s.shift === key.shiftKey &&
      s.meta === key.metaKey,
  );
  if (!shortcut) return null;
  if (key.repeat && !REPEATING.has(shortcut.action.kind)) return null;
  if (inField && fieldEdits(shortcut)) return null;
  return shortcut.action;
}
