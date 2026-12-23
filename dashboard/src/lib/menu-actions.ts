// What each of the app's menu items does on the page (T-512): what the same control does now, the tabs' on the window's
// tabs (T-514), Show Sidebar on the sidebar (T-515). Quit and New Window the app does itself, except in the menus the
// page draws (Windows, Linux, T-513).
import { inApp } from './api/http';
import type { MenuAction, MenuState, SystemItem } from './api/menu';
import { openUrl, reloadWindow } from './api/shell';
import type { TabActions } from './tab-actions';
import { back as goBack, currentAddress, forward as goForward } from './navigation';
import { pluginInfo } from './plugin-info';
import type { DialogId } from './dialogs';
import type { SettingsSection } from './address';
import type { ViewId } from './tabs';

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
  // The tab's history: in the app, the active title-bar tab's own (ATM-694); in the browser, its tab's
  back: () => void goBack(),
  forward: () => void goForward(),
  // In the app, through the app (ATM-584): the address is a route, which the app has no file for
  reload: () => void (inApp ? reloadWindow(() => location.reload()) : location.reload()),
  // In the app, in the user's browser (T-551): the window opens no new tab itself
  open: (url) => void (inApp ? openUrl(url) : window.open(url, '_blank', 'noopener,noreferrer')),
  copy: (text) => navigator.clipboard.writeText(text),
  focusSearch: () => document.querySelector<HTMLInputElement>('#task-search')?.focus(),
};

const VIEWS: Partial<Record<MenuAction['kind'], ViewId>> = {
  show_graph: 'graph',
  show_kanban: 'kanban',
  show_list: 'list',
  show_agents: 'agents',
  show_progress: 'progress',
  show_project: 'project',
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
  const view = VIEWS[action.kind];
  if (view) {
    if (target.onProject) target.selectTab(view);
    return;
  }
  switch (action.kind) {
    // Pages of their own (ATM-964): About is a section of Settings
    case 'about':
      target.openSettings('about');
      return;
    case 'help':
      target.openHelp();
      return;
    case 'connect_agents':
      target.openDialog('agents');
      return;
    // File ▸ Add to Inbox…, and the app's system-wide shortcut (ATM-1173)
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
      // Project-focused has no sidebar to show (ATM-804)
      if (target.withSidebar) target.toggleSidebar();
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
      // Quit and New Window are the app's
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

/** What the menu shows checked for `target`, and whether it has the Workspaces menu (`workspaces`: the Workspaces
 * feature, ATM-964) */
export function menuStateOf(target: MenuTarget, workspaces: boolean): MenuState {
  return {
    view: target.onProject ? target.tab : null,
    sidebar: target.withSidebar && target.sidebarOpen,
    filters: target.filtersOpen,
    archived: target.includeArchived,
    workspace: target.workspace,
    workspaces,
  };
}
