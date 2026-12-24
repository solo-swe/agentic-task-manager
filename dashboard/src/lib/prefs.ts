// Per-browser dashboard preferences in localStorage. Storage can be missing, blocked (private mode, file://,
// sandboxed previews) or hold junk, so every access falls back to defaults instead of throwing.

export const PREFS_KEY = 'atm-dashboard';

export interface Prefs {
  autoRefresh: boolean;
  autoRefreshSeconds: number;
  /** Last dashboard version whose release notes were opened */
  lastSeenVersion: string;
  /** The server build whose update notice the user dismissed ("Not now"); only another build shows it again */
  dismissedBuild: string;
  /** The app version whose update the user put off ("Not now"); only a newer one is offered again (T-483) */
  dismissedAppUpdate: string;
  kanbanGroupByPhase: boolean;
  /** 'system', 'light' or 'dark' (see appearance.ts) */
  mode: string;
  /** Theme id (see appearance.ts) */
  theme: string;
  /** How the board is drawn: a board style id (appearance.ts BOARD_STYLES; ATM-964) */
  board: string;
  /** The person's own theme colors, by mode then token (appearance.ts ThemeOverrides; ATM-964) */
  themeColors: Record<string, Record<string, string>>;
  /** How the document viewer's page looks: a document style id (see appearance.ts DOC_STYLES) */
  docStyle: string;
  /** How large a document's text is: a size id (see appearance.ts DOC_SIZES) */
  docSize: string;
  /** The app's layout as an earlier version let it be chosen (ATM-803); read once, by the upgrade (ATM-961), and
   * forgotten */
  layout: string;
  /** The overview shows only active projects (lib/projects.ts) */
  overviewActiveOnly: boolean;
  /** The overview's tab: 'projects' or 'board' (lib/routes.ts) */
  overviewTab: string;
  /** The All projects board shows a lane per project (lib/allboard.ts) */
  boardGroupByProject: boolean;
  /** The All projects board's search (T-261) */
  boardQuery: string;
  /** The All projects board shows the active sprints' tasks ('active', the default) or every task ('all'; T-340) */
  boardScope: string;
  /** The Inbox page shows its board ('board', the default) or its list ('list'; ATM-1172) */
  inboxLayout: string;
  /** The project the quick add last added to (ATM-1173), its id: the one it opens on next */
  quickAddProject: string;
  /** Where the document viewer is and how big (lib/documents.ts ViewerGeometry), or null for its default */
  documentViewer: { x: number; y: number; w: number; h: number } | null;
  /** The document viewer's zoom, in percent, by where it shows (ATM-864): `panel` (the window) and `page` */
  documentZoom: Record<string, number>;
  /** The document viewer's fitted zoom, by where it shows (ATM-864): 'width' or 'page'; none, its own level */
  documentZoomFit: Record<string, string>;
  /** The app's sidebar is shown (T-515) */
  sidebarOpen: boolean;
  /** The app's sidebar's width, in pixels (T-515) */
  sidebarWidth: number;
  /** The scope the app's sidebar was set to by hand (ATM-753): a project's id, or '' for All projects */
  sidebarScope: string;
  /** The sidebar's tabs have their project's color at their left edge (ATM-1091) */
  sidebarStripe: boolean;
  /** How the sidebar names a project: 'key', 'name' or 'both' (lib/sidebar-look.ts, ATM-1091) */
  sidebarProjectName: string;
  /** The sidebar's tabs before ATM-1151, Pinned and Open alike: 'titled' (each with its project) or 'grouped' (under a
   * header per project; ATM-1091). Read only as each section's layout until it has its own */
  sidebarTabLayout: string;
  /** Each sidebar section's tabs, by section ('pinned', 'open'): 'titled' or 'grouped' (ATM-1151) */
  sidebarTabLayouts: Record<string, string>;
  /** The sidebar's Pinned and Open tabs: 'minimal' (one line) or 'card' (with what they show's title; ATM-1110) */
  sidebarTabSize: string;
  /** The app's icon shows the workspace's needs-you count (T-517's switch, T-518's badge) */
  needsYouBadge: boolean;
  /** The app notifies when a project's needs-you count goes up (T-520) */
  needsYouNotify: boolean;
  /** What counts as needing the user: the kinds and the scope (lib/needs-you-choice.ts, ATM-1094) */
  needsYouChoice: Record<string, boolean>;
  /** The title bar shows the workspace's needs-you count (ATM-1094) */
  needsYouTitle: boolean;
  /** The sidebar's project rows show their needs-you count (ATM-1094) */
  needsYouTab: boolean;
  /** The Documents page's open folders, by project id (ATM-766): their paths */
  documentFolders: Record<string, string[]>;
  /** The colors picked for projects on the All projects board, by project id (ATM-795): an index of the palette */
  projectColors: Record<string, number>;
  /** The projects the Omniboard (its Board and List) leaves out, by id (ATM-796) */
  boardHidden: string[];
  /** The frozen tabs' addresses (ATM-890), so a tab that comes back after a restart (a pinned one) is frozen again */
  frozenTabs: string[];
  /** The workspaces whose tabs from an earlier version became their Projects rows (ATM-961): once each */
  rowsUpgraded: string[];
  /** The page each workspace's window showed when it last left the workspace, by workspace (lib/app-tabs.svelte.ts,
   * ATM-1258): a switch back after a restart opens it, not All Projects */
  workspaceTabs: Record<string, string>;
  /** The tab each project was last shown on, by project id (lib/project-tabs.ts, ATM-1074) */
  projectTabs: Record<string, string>;
  /** A review page's About box shows one line only, the description's first (CR-487 c1) */
  reviewAboutFolded: boolean;
}

/** Where a value is kept: the browser's, across restarts (`local`), or the window's, over a reload only (`session`) */
export type StorageScope = 'local' | 'session';

function storage(kept: StorageScope = 'local'): Storage | null {
  try {
    return (kept === 'session' ? globalThis.sessionStorage : globalThis.localStorage) ?? null;
  } catch {
    return null;
  }
}

/** Removes every key of the browser's storage that starts with `prefix` (an old format's, given up) */
export function forgetStored(prefix: string): void {
  try {
    const s = storage();
    if (!s) return;
    const keys = Array.from({ length: s.length }, (_, i) => s.key(i)).filter(
      (k): k is string => !!k?.startsWith(prefix),
    );
    for (const key of keys) s.removeItem(key);
  } catch {
    // Storage blocked: nothing to forget
  }
}

/** True only if values can actually be written and read back (not just if localStorage exists). */
export function storageAvailable(): boolean {
  try {
    const s = storage();
    if (!s) return false;
    const probe = PREFS_KEY + ':probe';
    s.setItem(probe, '1');
    const ok = s.getItem(probe) === '1';
    s.removeItem(probe);
    return ok;
  } catch {
    return false;
  }
}

/** The JSON object stored under `key`, or {} when it is missing, unreadable or not an object. */
export function readStored(key: string, kept: StorageScope = 'local'): Record<string, unknown> {
  try {
    const raw = storage(kept)?.getItem(key);
    const value: unknown = raw ? JSON.parse(raw) : {};
    return value && typeof value === 'object' && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

/** Stores `value` as JSON under `key`, or removes the key for null; silently does nothing without storage. */
export function writeStored(key: string, value: object | null, kept: StorageScope = 'local'): void {
  try {
    if (value === null) storage(kept)?.removeItem(key);
    else storage(kept)?.setItem(key, JSON.stringify(value));
  } catch {
    // Quota exceeded or storage blocked: preferences are a convenience, not state we must keep.
  }
}

function readAll(): Partial<Prefs> {
  return readStored(PREFS_KEY) as Partial<Prefs>;
}

/** The stored value, or `fallback` when it is missing, unreadable or of the wrong type. */
export function getPref<K extends keyof Prefs>(key: K, fallback: Prefs[K]): Prefs[K] {
  const value = readAll()[key];
  return typeof value === typeof fallback ? (value as Prefs[K]) : fallback;
}

/** Stores the value; silently does nothing when storage is unavailable. */
export function setPref<K extends keyof Prefs>(key: K, value: Prefs[K]): void {
  writeStored(PREFS_KEY, { ...readAll(), [key]: value });
}
