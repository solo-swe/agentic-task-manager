import { Channel, invoke } from '@tauri-apps/api/core';
import type { ShortcutChoice } from '$generated/api';

/** What a menu item asks for (the app's `MenuAction`) */
export type MenuAction =
  | {
      kind:
        | 'about'
        | 'check_for_updates'
        | 'settings'
        | 'connect_agents'
        | 'new_tab'
        | 'new_window'
        | 'close_tab'
        | 'reopen_closed_tab'
        | 'quick_add'
        | 'copy_link'
        | 'find'
        | 'toggle_sidebar'
        | 'toggle_filters'
        | 'toggle_archived'
        | 'reload'
        | 'back'
        | 'forward'
        | 'overview'
        | 'next_workspace'
        | 'previous_workspace'
        | 'configure_workspaces'
        | 'next_tab'
        | 'previous_tab'
        | 'move_tab_to_new_window'
        | 'help'
        | 'whats_new'
        | 'github'
        | 'compmd'
        | 'quit';
    }
  | { kind: 'project' | 'workspace'; id: string }
  | { kind: 'view'; id: string };

/** A tab of a project's page as the View menu lists it (the app's `MenuTab`, ATM-1320): its number in the tab bar,
 * 1 to 9, or none */
export interface MenuTab {
  tab: string;
  label: string;
  number: number | null;
}

/** What the menu shows checked for this window (the app's `MenuState`) */
export interface MenuState {
  view: string | null;
  sidebar: boolean;
  filters: boolean;
  archived: boolean;
  workspace: string | null;
  /** The Features' Workspaces switch (ATM-964): off, the bar has no Workspaces menu */
  workspaces: boolean;
  /** The zoom shell is on (ATM-1453): File has New Tab */
  zoom_shell: boolean;
  /** The project's tabs, the tab bar's first in its order: the View menu's items (ATM-1320) */
  tabs: MenuTab[];
  /** The keys the user changed on this platform family (ATM-1324): the menus show and run the keys in force */
  keys: ShortcutChoice[];
}

/** One of the system's own items, which the page carries out where it draws the menus */
export type SystemItem =
  | 'undo'
  | 'redo'
  | 'cut'
  | 'copy'
  | 'paste'
  | 'select_all'
  | 'services'
  | 'hide'
  | 'hide_others'
  | 'show_all'
  | 'minimize'
  | 'zoom'
  | 'fullscreen';

/** An entry of a menu (the app's `MenuEntry`) */
export type MenuEntry =
  | { type: 'item'; action: MenuAction; label: string; accelerator: string | null; checked: boolean | null }
  | { type: 'system'; item: SystemItem }
  | { type: 'separator' }
  | { type: 'submenu'; label: string; entries: MenuEntry[] };

/** A menu of the bar (the app's `MenuDef`) */
export interface MenuDef {
  label: string;
  windows: boolean;
  entries: MenuEntry[];
}

/** The calling window's menus, for the page to draw (Windows, Linux); none when the app can't say */
export async function menuDefinition(): Promise<MenuDef[]> {
  try {
    return await invoke<MenuDef[]>('menu');
  } catch (e) {
    console.error('Asking the app for its menus failed:', e);
    return [];
  }
}

const KEY_NAMES: Record<string, string> = {
  Comma: ',',
  Slash: '/',
  BracketLeft: '[',
  BracketRight: ']',
  ArrowLeft: '←',
  ArrowRight: '→',
};

const MAC_MODIFIERS: Record<string, string> = {
  Ctrl: '⌃',
  Control: '⌃',
  Alt: '⌥',
  Option: '⌥',
  Shift: '⇧',
  CmdOrCtrl: '⌘',
  CommandOrControl: '⌘',
  Cmd: '⌘',
  Command: '⌘',
  Super: '⌘',
};

const MAC_ORDER = ['⌃', '⌥', '⇧', '⌘'];

const OTHER_MODIFIERS: Record<string, string> = {
  CmdOrCtrl: 'Ctrl',
  CommandOrControl: 'Ctrl',
  Control: 'Ctrl',
  Option: 'Alt',
};

const OTHERS_ORDER = ['Ctrl', 'Alt', 'Shift'];

const keyName = (part: string) => KEY_NAMES[part] ?? part.replace(/^Digit/, '');

function modifierNames(parts: readonly string[], mac: boolean): string[] {
  if (mac) {
    const symbols = parts.map((part) => MAC_MODIFIERS[part] ?? part);
    return MAC_ORDER.filter((m) => symbols.includes(m));
  }
  const names = parts.map((part) => OTHER_MODIFIERS[part] ?? part);
  return [...OTHERS_ORDER.filter((m) => names.includes(m)), ...names.filter((m) => !OTHERS_ORDER.includes(m))];
}

/** A shortcut as the menu shows it: on Windows and Linux `Shift+CmdOrCtrl+Digit1` is `Ctrl+Shift+1`, its modifiers in
 * Ctrl, Alt, Shift order; on a Mac its modifiers are symbols in the Mac's order, `Shift+CmdOrCtrl+O` is `⇧⌘O` */
export function shortcutLabel(accelerator: string | null, mac = false): string {
  if (!accelerator) return '';
  const parts = accelerator.split('+');
  const key = keyName(parts.pop() ?? '');
  return [...modifierNames(parts, mac), key].join(mac ? '' : '+');
}

/** Modifiers alone, as `shortcutLabel` writes them: `Alt+CmdOrCtrl` is `⌥⌘` on a Mac */
export function modifiersLabel(modifiers: string, mac = false): string {
  return modifierNames(modifiers.split('+'), mac).join(mac ? '' : '+');
}

/** Listen for the menu's actions, `run` each one */
export async function listenForMenu(run: (action: MenuAction) => void): Promise<void> {
  const channel = new Channel<MenuAction>();
  channel.onmessage = (action) => {
    if (action && typeof action === 'object' && typeof action.kind === 'string') run(action);
  };
  await invoke('subscribe_menu', { channel });
}

/** Tell the app what this window's menu shows checked */
export async function reportMenuState(shown: MenuState): Promise<void> {
  try {
    await invoke('menu_state', { shown });
  } catch (e) {
    console.error('Telling the app what the menu shows failed:', e);
  }
}
