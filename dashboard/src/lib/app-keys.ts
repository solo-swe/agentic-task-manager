import { shortcutLabel, type MenuAction, type MenuDef, type MenuEntry } from './api/menu';
import type { KeyRow } from './reviews/keys';

/** `?` opens the list of keys: alone, never held down, nor typed in a field (docs/keyboard-shortcuts-design.md §3.6) */
export function isKeysKey(e: Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'repeat' | 'target'>) {
  if (e.key !== '?' || e.metaKey || e.ctrlKey || e.altKey || e.repeat) return false;
  const target = e.target as { closest?: (selector: string) => unknown } | null;
  return !(
    typeof target?.closest === 'function' &&
    target.closest('input, textarea, select, [contenteditable=""], [contenteditable="true"]')
  );
}

const ALIASES: Partial<Record<MenuAction['kind'], string>> = {
  close_tab: 'Ctrl+F4',
  next_tab: 'Ctrl+PageDown',
  previous_tab: 'Ctrl+PageUp',
};

/** The menus' items that have a key, in their order, a project's tabs left out (one row of their own says them); on
 * Windows and Linux with the tab items' other keys (§3.7) */
export function menuKeys(menus: readonly MenuDef[], mac: boolean): KeyRow[] {
  const rows: KeyRow[] = [];
  const walk = (entries: readonly MenuEntry[]) => {
    for (const entry of entries) {
      if (entry.type === 'submenu') walk(entry.entries);
      else if (entry.type === 'item' && entry.accelerator && entry.action.kind !== 'view') {
        const alias = mac ? undefined : ALIASES[entry.action.kind];
        const keys = [shortcutLabel(entry.accelerator, mac), ...(alias ? [alias] : [])];
        rows.push({ keys, does: entry.label.replace(/…$/, '') });
      }
    }
  };
  for (const menu of menus) walk(menu.entries);
  return rows;
}

/** The keys the page has of its own on every page: in the app the sidebar's entries and the project's tabs by number,
 * in a browser the tabs only, as the browser keeps ⌘1 to ⌘9 */
export function ownKeys(mac: boolean, inApp: boolean): KeyRow[] {
  const cmd = mac ? '⌘' : 'Ctrl+';
  const tab = mac ? '⌥⌘' : 'Ctrl+Shift+';
  const held = mac ? '⌘' : 'Ctrl';
  const tabHeld = mac ? '⌥⌘' : 'Ctrl+Shift';
  const entries: KeyRow[] = [
    { keys: [`${cmd}1 to ${cmd}8`, `${cmd}9`], does: 'The sidebar’s entries in order; the last one' },
    { keys: [`Hold ${held}`], does: 'The sidebar’s numbers' },
  ];
  return [
    ...(inApp ? entries : []),
    { keys: [`${tab}1 to ${tab}9`], does: 'The project’s tabs in their order' },
    { keys: [`Hold ${tabHeld}`], does: 'The tab bar’s numbers' },
  ];
}

/** Keys of every page that aren't a menu's */
export function everywhereKeys(): KeyRow[] {
  return [
    { keys: ['q'], does: 'Add to the inbox' },
    { keys: ['?'], does: 'This list' },
  ];
}

/** The app's part of the list (§3.6): the page's own numbers, the menus' keys, then the keys of every page */
export function appKeys(menus: readonly MenuDef[], mac: boolean, inApp: boolean): KeyRow[] {
  return [...ownKeys(mac, inApp), ...(inApp ? menuKeys(menus, mac) : []), ...everywhereKeys()];
}
