// The atm app's window (T-511, docs/app-desktop-ui-design.md §1a): what it has of the platform's own, its title, and
// a new window at one of the dashboard's pages. Each command acts on the window that calls it
// (app/src-tauri/src/windows.rs). In the browser none of this applies.
import { Channel, invoke } from '@tauri-apps/api/core';
import { linkTarget } from './links';
import type { NeedsYouChoice } from '../needs-you-choice';

/** What the window has of the platform's own: the page draws only the rest */
export interface AppShell {
  /** The system's menu bar has the app's menus (macOS): the page draws none */
  system_menu_bar: boolean;
  /** The system draws the window's buttons over the page (macOS): the page leaves room for them */
  system_window_buttons: boolean;
  /** The system draws the window's title bar above the page (Windows, ATM-1026): its buttons, dragging and a double
   * click are the system's, so the page draws no window buttons and drags nothing */
  system_title_bar: boolean;
}

/** In the browser, and when the app can't say: the page's own shell, as now */
export const NO_SHELL: AppShell = { system_menu_bar: false, system_window_buttons: false, system_title_bar: false };

/** Whether the page draws the window's frame: its buttons, and its bars drag the window (Linux; the app's
 * `page_draws_frame`) */
export const pageDrawsFrame = (shell: AppShell): boolean => !shell.system_window_buttons && !shell.system_title_bar;

let asked: Promise<AppShell> | null = null;

/** The window's shell, asked once */
export function appShell(): Promise<AppShell> {
  asked ??= invoke<AppShell>('shell').catch((e: unknown) => {
    console.error('Asking the app for its window failed:', e);
    return NO_SHELL;
  });
  return asked;
}

/** Forget the shell asked (tests) */
export function resetAppShell(): void {
  asked = null;
}

/** Give the window `title` (the window switcher's, the taskbar's), as the page sets `document.title` */
export async function setWindowTitle(title: string): Promise<void> {
  try {
    await invoke('set_title', { title });
  } catch (e) {
    console.error('Setting the window’s title failed:', e);
  }
}

/** One of the window commands (T-513): on the calling window; a failure is only logged */
async function windowCommand(
  command: 'minimize' | 'toggle_maximize' | 'close_window' | 'start_dragging' | 'print_window',
) {
  try {
    await invoke(command);
  } catch (e) {
    console.error(`The window's ${command} failed:`, e);
  }
}

/** The page's window buttons (Windows, Linux) and its bars (a drag, a double click) */
export const minimizeWindow = () => windowCommand('minimize');
export const toggleMaximizeWindow = () => windowCommand('toggle_maximize');
export const closeWindow = () => windowCommand('close_window');
export const startDragging = () => windowCommand('start_dragging');
/** The system's print dialog for the window's page (ATM-909): `window.print()` does nothing in the app's WKWebView */
export const printWindow = () => windowCommand('print_window');

/** What a mouse-down on a bar does: a drag, or a double click maximizing, unless it is on one of the bar's controls or
 * outside the bar's own band. A popover the bar holds (a review's Submit form, ATM-863) is drawn below it: a press
 * there is the popover's. On macOS a drag would also take the mouse-up from the page */
export function onBarMouseDown(e: MouseEvent): void {
  if (e.button !== 0) return;
  const target = e.target as Element | null;
  const controls =
    'button, a, input, select, textarea, [role="menuitem"], [role="menubar"], [role="tab"], [data-no-drag]';
  if (target?.closest(controls)) return;
  if (e.currentTarget instanceof Element) {
    const band = e.currentTarget.getBoundingClientRect();
    if (e.clientY < band.top || e.clientY > band.bottom) return;
  }
  e.preventDefault();
  void (e.detail === 2 ? toggleMaximizeWindow() : startDragging());
}

/** A window's tabs as the app keeps them for the next start (T-518): their addresses, in order, and the active one;
 * how many of the first are pinned (an older file's: the app keeps the pinned apart now, ATM-842), and whether the
 * others close when the app quits (tab-focused, ATM-808). `workspace`: the one the window shows; `active_pinned`: when
 * a pinned tab is active, its place among that workspace's pinned (ATM-842) */
export interface KeptTabs {
  addresses: string[];
  active: number;
  pinned?: number;
  open_close_on_quit?: boolean;
  workspace?: string;
  active_pinned?: number | null;
}

/** Each workspace's pinned tabs as the app shares them between its windows (ATM-842); none outside the app or when it
 * can't say */
export async function sharedPins(): Promise<Record<string, string[]>> {
  try {
    const pins = await invoke<Record<string, string[]>>('pinned_tabs');
    const checked: Record<string, string[]> = {};
    for (const [workspace, addresses] of Object.entries(pins ?? {})) {
      const pages = addresses.map(linkTarget).filter((a): a is string => a !== null);
      if (pages.length) checked[workspace] = pages;
    }
    return checked;
  } catch (e) {
    console.error('Asking the app for the pinned tabs failed:', e);
    return {};
  }
}

/** This window's pinned tabs of `workspace` changed: the app keeps them and tells its other windows (ATM-842) */
export async function sharePins(workspace: string, addresses: string[]): Promise<void> {
  try {
    await invoke('set_pinned_tabs', { workspace, addresses });
  } catch (e) {
    console.error('Sharing the pinned tabs failed:', e);
  }
}

/** Be told when another window changes a workspace's pinned tabs (ATM-842) */
export async function listenForPins(take: (workspace: string, addresses: string[]) => void): Promise<void> {
  const channel = new Channel<{ workspace: string; addresses: string[] }>();
  channel.onmessage = (pins) => {
    if (pins && typeof pins.workspace === 'string' && Array.isArray(pins.addresses)) {
      take(
        pins.workspace,
        pins.addresses.map(linkTarget).filter((a): a is string => a !== null),
      );
    }
  };
  await invoke('subscribe_pinned_tabs', { channel });
}

/** Reload the window (ATM-584): the app loads its page again from the app's own page, never the address the page is
 * at (a route the app has no file for), and gives it back the tabs it shows now. When the app can't, the page as it
 * is reloads (`fallback`) */
export async function reloadWindow(fallback: () => void): Promise<void> {
  try {
    await invoke('reload_window');
  } catch (e) {
    console.error('Asking the app to reload the window failed:', e);
    fallback();
  }
}

/** The tabs the window comes back with when the app starts, or after a Reload (once; none for a new window) */
export async function restoredTabs(): Promise<KeptTabs | null> {
  try {
    const kept = await invoke<KeptTabs | null>('restored_tabs');
    if (!kept) return null;
    // The pinned ones are the first; one dropped here (not a page) is no longer counted among them
    const checked = kept.addresses.map((a, at) => ({ address: linkTarget(a), pinned: at < (kept.pinned ?? 0) }));
    const shown = checked.filter((t): t is { address: string; pinned: boolean } => t.address !== null);
    const addresses = shown.map((t) => t.address);
    // A window whose open tabs closed on quit comes back with none: its workspace's pinned ones, or New Tab (ATM-842)
    return addresses.length || kept.workspace
      ? {
          addresses,
          active: Math.max(0, Math.min(kept.active, addresses.length - 1)),
          pinned: shown.filter((t) => t.pinned).length,
          ...(kept.workspace ? { workspace: kept.workspace } : {}),
          active_pinned: kept.active_pinned ?? null,
        }
      : null;
  } catch (e) {
    console.error('Asking the app for the window’s tabs failed:', e);
    return null;
  }
}

/** The window's tabs, for the app to bring back next time (T-518) */
export async function saveTabs(tabs: KeptTabs): Promise<void> {
  try {
    await invoke('save_tabs', { tabs });
  } catch (e) {
    console.error('Keeping the window’s tabs failed:', e);
  }
}

/** What needs the user (T-518, T-520): the page shows `workspace`, whose projects (or the user's Settings) changed;
 * the app reads how many things need the user in them, of what `choice` counts (ATM-1094), shows the total on its
 * icon (`badge`) and notifies a project whose count went up (`notify`). The counts and the notifications' text are
 * the app's own */
export async function reportNeedsYou(
  workspace: string,
  choice: NeedsYouChoice,
  badge: boolean,
  notify: boolean,
): Promise<void> {
  try {
    await invoke('needs_you', { workspace, choice, badge, notify });
  } catch (e) {
    console.error('Telling the app what needs you failed:', e);
  }
}

/** Open `url`, an external link (`https:`, `http:`, `mailto:`), in the user's browser or mail app (T-551): the window
 * opens none itself. The app checks it again (`open_url`); a refusal is only logged */
export async function openUrl(url: string): Promise<void> {
  try {
    await invoke('open_url', { url });
  } catch (e) {
    console.error('Opening the link failed:', e);
  }
}

/** Open a new window at `address`, one of the dashboard's pages (the app checks it again); whether it opened */
export async function openWindow(address: string): Promise<boolean> {
  const target = linkTarget(address);
  if (!target) return false;
  try {
    await invoke('open_window', { address: target });
    return true;
  } catch (e) {
    console.error('Opening a window failed:', e);
    return false;
  }
}
