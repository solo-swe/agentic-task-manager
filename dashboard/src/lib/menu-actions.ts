import { inApp } from './api/http';
import type { ShortcutChoice } from '$generated/api';
import type { MenuAction, MenuState, MenuTab, SystemItem } from './api/menu';
import { openUrl, reloadWindow } from './api/shell';
import type { TabActions } from './tab-actions';
import { back as goBack, currentAddress, forward as goForward } from './navigation';
import { pluginInfo } from './plugin-info';
import type { DialogId } from './dialogs';
import { placeAddress, type SettingsSection } from './address';
import type { CrumbSources } from './crumbs';
import { topAddress } from './tab-strip';
import { isView, PROJECT_TABS, VIEW_LABELS, type ViewId } from './tabs';

/** CompMD's site, Help ▸ CompMD */
export const COMPMD_URL = 'https://compmd.dev/';

/** What the menu's actions act on: the dashboard's state, and the page's own (in tests, stand-ins) */
export interface MenuTarget {
  readonly onProject: boolean;
  readonly tab: ViewId;
  readonly includeArchived: boolean;
  readonly workspace: string;
  filtersOpen: boolean;
  readonly sidebarOpen: boolean;
  /** Whether the window has a sidebar: the tab-focused layout only (ATM-804) */
  readonly withSidebar: boolean;
  toggleSidebar(): void;
  /** The zoom shell is on: no sidebar, its tabs on the strip, all of them in its ▾ (ATM-1448) */
  readonly zoomShell: boolean;
  openTabsOpen: boolean;
  /** What the zoom shell's places are named from: where its New Tab opens */
  readonly crumbSources: CrumbSources;
  openDialog(id: DialogId): void;
  /** The Settings page (ATM-964), on `section` */
  openSettings(section?: SettingsSection): void;
  /** The Help page (ATM-964) */
  openHelp(): void;
  openWhatsNew(): void;
  selectTab(tab: ViewId): void;
  setIncludeArchived(on: boolean): void;
  openProject(id: string | null): void;
  openWorkspace(id: string): void;
  /** The workspaces, in the user's order (ATM-846: Next and Previous Workspace) */
  readonly workspaces: readonly { id: string }[];
  /** The Workspaces screen (ATM-844), on the workspace shown */
  openWorkspaces(): void;
  /** What the page offers to update: Check for Updates asks for the app's */
  readonly updates: { checkAppUpdate(now?: number, force?: boolean): Promise<void> };
}

/** The workspace `step` places after `current` in `ids` (around the ends); none with fewer than two */
export function workspaceAfter(ids: readonly string[], current: string, step: 1 | -1): string | null {
  if (ids.length < 2) return null;
  const at = ids.indexOf(current);
  const from = at < 0 ? (step === 1 ? -1 : 0) : at;
  return ids[(from + step + ids.length) % ids.length];
}

/** What the page itself does for some actions (the browser's, in the app's webview) */
export interface PageActions {
  back(): void;
  forward(): void;
  reload(): void;
  open(url: string): void;
  copy(text: string): Promise<void>;
  focusSearch(): void;
}

export const pageActions: PageActions = {
  back: () => void goBack(),
  forward: () => void goForward(),
  reload: () => void (inApp ? reloadWindow(() => location.reload()) : location.reload()),
  open: (url) => void (inApp ? openUrl(url) : window.open(url, '_blank', 'noopener,noreferrer')),
  copy: (text) => navigator.clipboard.writeText(text),
  focusSearch: () => document.querySelector<HTMLInputElement>('#task-search')?.focus(),
};

/** The deep link to the page shown: `atm://` and its address */
export function pageLink(address: string = currentAddress()): string {
  return `atm:/${address}`;
}

/** Do what `action` asks, on `target`; the tab items on `tabs` (the app's, T-514) */
export function runMenuAction(
  action: MenuAction,
  target: MenuTarget,
  page: PageActions = pageActions,
  tabs?: TabActions,
): void {
  switch (action.kind) {
    case 'view':
      if (target.onProject && isView(action.id)) target.selectTab(action.id);
      return;
    case 'about':
      target.openSettings('about');
      return;
    case 'help':
      target.openHelp();
      return;
    case 'connect_agents':
      target.openDialog('agents');
      return;
    case 'quick_add':
      target.openDialog('quick-add');
      return;
    case 'whats_new':
      target.openWhatsNew();
      return;
    case 'check_for_updates':
      void target.updates.checkAppUpdate(Date.now(), true);
      return;
    case 'settings':
      target.openSettings();
      return;
    case 'toggle_filters':
      target.filtersOpen = !target.filtersOpen;
      return;
    case 'toggle_archived':
      target.setIncludeArchived(!target.includeArchived);
      return;
    case 'toggle_sidebar':
      if (target.zoomShell) target.openTabsOpen = !target.openTabsOpen;
      else if (target.withSidebar) target.toggleSidebar();
      return;
    case 'find':
      page.focusSearch();
      return;
    case 'copy_link':
      void page.copy(pageLink()).catch((e: unknown) => console.error('Copying the link failed:', e));
      return;
    case 'reload':
      page.reload();
      return;
    case 'back':
      page.back();
      return;
    case 'forward':
      page.forward();
      return;
    case 'overview':
      target.openProject(null);
      return;
    case 'project':
      target.openProject(action.id);
      return;
    case 'workspace':
      target.openWorkspace(action.id);
      return;
    case 'next_workspace':
    case 'previous_workspace': {
      const ids = target.workspaces.map((w) => w.id);
      const next = workspaceAfter(ids, target.workspace, action.kind === 'next_workspace' ? 1 : -1);
      if (next) target.openWorkspace(next);
      return;
    }
    case 'configure_workspaces':
      target.openWorkspaces();
      return;
    case 'github':
      page.open(pluginInfo.repository);
      return;
    case 'compmd':
      page.open(COMPMD_URL);
      return;
    case 'new_tab':
      tabs?.duplicate(
        target.zoomShell
          ? topAddress(currentAddress(), target.crumbSources)
          : placeAddress({ level: 'page', page: 'new' }),
      );
      return;
    case 'close_tab':
      tabs?.close();
      return;
    case 'reopen_closed_tab':
      tabs?.reopen();
      return;
    case 'next_tab':
      tabs?.step(1);
      return;
    case 'previous_tab':
      tabs?.step(-1);
      return;
    case 'move_tab_to_new_window':
      tabs?.toWindow();
      return;
    default:
      return;
  }
}

/** The window commands the menus the page draws (Windows, Linux, T-513) need: there the app doesn't see the click */
export interface WindowActions {
  openWindow(address: string): Promise<unknown>;
  closeWindow(): Promise<unknown>;
  minimize(): Promise<unknown>;
  exec(command: 'undo' | 'redo' | 'cut' | 'copy' | 'paste' | 'selectAll'): void;
}

/** An item of a menu the page draws: what the menu bar's would do (Quit closes this window; with the last, the app) */
export function runDrawnAction(
  action: MenuAction,
  target: MenuTarget,
  window: WindowActions,
  page: PageActions = pageActions,
  tabs?: TabActions,
): void {
  if (action.kind === 'quit') void window.closeWindow();
  else if (action.kind === 'new_window') void window.openWindow('/');
  else runMenuAction(action, target, page, tabs);
}

/** One of the system's items in a menu the page draws; those only macOS has do nothing */
export function runSystemItem(item: SystemItem, window: WindowActions): void {
  const commands: Partial<Record<SystemItem, Parameters<WindowActions['exec']>[0]>> = {
    undo: 'undo',
    redo: 'redo',
    cut: 'cut',
    copy: 'copy',
    paste: 'paste',
    select_all: 'selectAll',
  };
  const command = commands[item];
  if (command) window.exec(command);
  else if (item === 'minimize') void window.minimize();
}

function menuTabs(bar: readonly string[]): MenuTab[] {
  const shown = bar.filter(isView);
  const others = PROJECT_TABS.filter((tab) => !shown.includes(tab));
  return [
    ...shown.map((tab, at) => ({ tab, label: VIEW_LABELS[tab], number: at < 9 ? at + 1 : null })),
    ...others.map((tab) => ({ tab, label: VIEW_LABELS[tab], number: null })),
  ];
}

/** What the menu shows checked for `target`, whether it has the Workspaces menu (`workspaces`: the Workspaces
 * feature, ATM-964), the View menu's tabs from the project's tab bar (`bar`, ATM-1320), and the keys the user changed
 * on this platform family (`keys`, ATM-1324) */
export function menuStateOf(
  target: MenuTarget,
  workspaces: boolean,
  bar: readonly string[],
  keys: readonly ShortcutChoice[],
): MenuState {
  return {
    keys: [...keys],
    view: target.onProject ? target.tab : null,
    sidebar: target.withSidebar && target.sidebarOpen,
    filters: target.filtersOpen,
    archived: target.includeArchived,
    workspace: target.workspace,
    workspaces,
    zoom_shell: target.zoomShell,
    tabs: menuTabs(bar),
  };
}
