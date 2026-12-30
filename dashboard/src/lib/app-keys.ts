import { shortcutLabel, type MenuAction, type MenuDef, type MenuEntry } from './api/menu';
import { levelUp, type CrumbSources } from './crumbs';
import type { SwitcherEntries } from './project-switcher';
import type { KeyRow } from './reviews/keys';
import { heldLabel, keyLabel, numberLabel, numberPressed, pressed, type KeyPress, type Keymap } from './shortcuts';

const TYPING = 'input, textarea, select, [contenteditable=""], [contenteditable="true"]';

type PageKeyPress = KeyPress & Pick<KeyboardEvent, 'repeat' | 'target'>;

const typing = (e: PageKeyPress) => {
  const target = e.target as { closest?: (selector: string) => unknown } | null;
  return typeof target?.closest === 'function' && !!target.closest(TYPING);
};

/** The list of keys' key (`?` by default) opens it: never held down, nor typed in a field
 * (docs/keyboard-shortcuts-design.md §3.6) */
export function isKeysKey(e: PageKeyPress, map: Keymap) {
  return !e.repeat && pressed(e, map, 'show_keys') && !typing(e);
}

/** Where the zoom shell's key (Backspace by default, ATM-1397) goes from `address`: the level one up; none while
 * typing in a field or an editor, held down, or at the top */
export function levelUpTarget(e: PageKeyPress, map: Keymap, address: string, sources: CrumbSources): string | null {
  if (e.repeat || !pressed(e, map, 'level_up') || typing(e)) return null;
  return levelUp(address, sources);
}

/** Where the project switcher's modifier with a digit goes (ATM-1414): the entry of that number, 0 All projects; none
 * without a switcher, for a number past its entries, held down, or while typing */
export function switcherTarget(e: PageKeyPress, map: Keymap, entries: SwitcherEntries | null): string | null {
  const n = entries && !e.repeat ? numberPressed(e, map, 'switcher_entries') : null;
  if (n === null || typing(e)) return null;
  return [...entries!.bar, ...entries!.more].find((entry) => entry.number === n)?.address ?? null;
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

/** The keys the page has of its own on every page, as in force: in the app the sidebar's entries (under the zoom shell
 * its tabs, ATM-1453) and the project's tabs by number, in a browser the tabs only, as the browser keeps ⌘1 to ⌘9; a
 * pair taken away left out */
export function ownKeys(map: Keymap, inApp: boolean, zoom = false): KeyRow[] {
  const rows: KeyRow[] = [];
  const entry = (n: number) => numberLabel(map, 'sidebar_entries', n);
  const entriesHeld = heldLabel(map, 'sidebar_entries');
  if (inApp && zoom && entriesHeld !== null)
    rows.push({ keys: [`${entry(1)} to ${entry(8)}`, `${entry(9)}`], does: 'The tabs in order; the last one' });
  else if (inApp && entriesHeld !== null)
    rows.push(
      { keys: [`${entry(1)} to ${entry(8)}`, `${entry(9)}`], does: 'The sidebar’s entries in order; the last one' },
      { keys: [`Hold ${entriesHeld}`], does: 'The sidebar’s numbers' },
    );
  const tab = (n: number) => numberLabel(map, 'project_tabs', n);
  const tabsHeld = heldLabel(map, 'project_tabs');
  if (tabsHeld !== null)
    rows.push(
      { keys: [`${tab(1)} to ${tab(9)}`], does: 'The project’s tabs in their order' },
      { keys: [`Hold ${tabsHeld}`], does: 'The tab bar’s numbers' },
    );
  return rows;
}

/** Keys of every page that aren't a menu's, as in force; one taken away left out; the zoom shell's under it only */
export function everywhereKeys(map: Keymap, zoom = false): KeyRow[] {
  const rows: KeyRow[] = [];
  const quickAdd = keyLabel(map, 'add_to_inbox');
  if (quickAdd !== null) rows.push({ keys: [quickAdd], does: 'Add to the inbox' });
  const up = zoom ? keyLabel(map, 'level_up') : null;
  if (up !== null) rows.push({ keys: [up], does: 'One level up' });
  const entry = (n: number) => numberLabel(map, 'switcher_entries', n);
  if (zoom && entry(0) !== null)
    rows.push({ keys: [`${entry(0)} to ${entry(9)}`], does: 'The project switcher’s entries, 0 All projects' });
  const keys = keyLabel(map, 'show_keys');
  if (keys !== null) rows.push({ keys: [keys], does: 'This list' });
  return rows;
}

/** The app's part of the list (§3.6): the page's own numbers, the menus' keys, then the keys of every page */
export function appKeys(menus: readonly MenuDef[], map: Keymap, inApp: boolean, zoom = false): KeyRow[] {
  return [...ownKeys(map, inApp, zoom), ...(inApp ? menuKeys(menus, map.mac) : []), ...everywhereKeys(map, zoom)];
}
