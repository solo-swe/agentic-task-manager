// The selected dashboard view lives in the address (/projects/<id>/kanban, lib/address.ts) so it survives reloads and
// can be shared. The address's other parameters are kept.
//
// The page shows its views as one flat row of tabs (ATM-902, docs/ui-simplification-design.md §2): `PROJECT_TABS` and
// `ALL_TABS`, in their default order. The items (`PROJECT_ITEM_VIEWS`, `ALL_ITEM_VIEWS`) still group them for the
// app's tab titles and its New Tab chooser, until the sidebar's Projects section replaces them (ATM-904).
import { addressParams, formatAddress, type Item, type OverviewTab } from './address';
import { FILTER_GROUPS } from './filters';

/** A project's views, in their items' order */
export const VIEWS = [
  'project',
  'inbox',
  'kanban',
  'list',
  'graph',
  'timeline',
  'reviews',
  'documents',
  'progress',
  'agents',
] as const;
export type ViewId = (typeof VIEWS)[number];
/** The views the Sprint filter applies to, the ones whose address names it (?sprint=, T-323): the Overview and the
 * task views. Not the Inbox, the Code Reviews or the Documents: on them the address never gains it (ATM-784: a reload
 * on a review pushed an entry with it, so Back took two steps) */
export const SPRINT_VIEWS: ReadonlySet<ViewId> = new Set(['project', 'kanban', 'list', 'graph', 'progress', 'agents']);

/** A project's tabs, in their default order (docs/ui-simplification-design.md §5.1): Kanban first */
export const PROJECT_TABS: readonly ViewId[] = [
  'kanban',
  'list',
  'graph',
  'project',
  'inbox',
  'reviews',
  'documents',
  'timeline',
  'progress',
  'agents',
];

/** All projects' tabs, in their default order (docs/ui-simplification-design.md §5.1): Overview first */
export const ALL_TABS: readonly OverviewTab[] = [
  'projects',
  'board',
  'list',
  'reviews',
  'timeline',
  'progress',
  'agents',
];

/** A project without a tab in its address opens on its first tab, the Kanban (ATM-902,
 * docs/ui-simplification-design.md §2.1: Ebru, CR-279), no longer on its Overview */
export const DEFAULT_VIEW: ViewId = PROJECT_TABS[0];

/** The views' names, as their tabs name them (ATM-902: Kanban and Task List, as ATM-IN-36 names them; the graph is
 * Dependencies); their addresses keep `kanban`, `list` and `graph`, so old links still work */
export const VIEW_LABELS: Record<ViewId, string> = {
  project: 'Overview',
  inbox: 'Inbox',
  kanban: 'Kanban',
  list: 'Task List',
  graph: 'Dependencies',
  reviews: 'Code Reviews',
  documents: 'Documents',
  progress: 'Progress',
  agents: 'Agents',
  timeline: 'Timeline',
};

export const VIEW_ICONS = {
  project: 'layout-dashboard',
  inbox: 'inbox',
  kanban: 'square-kanban',
  list: 'list-todo',
  graph: 'network',
  reviews: 'file-diff',
  documents: 'file-text',
  progress: 'trending-up',
  agents: 'bot',
  timeline: 'calendar',
} as const satisfies Record<ViewId, string>;

/** The items' icons (docs/sidebar-overhaul-design.md §1) */
export const ITEM_ICONS = {
  overview: 'layout-dashboard',
  inbox: 'inbox',
  tasks: 'square-kanban',
  timeline: 'calendar',
  reviews: 'file-diff',
  documents: 'file-text',
  analysis: 'trending-up',
} as const satisfies Record<Item, string>;

/** Each item's views (the app's tab titles and New Tab chooser, until ATM-904): the first is where the item opens */
export const PROJECT_ITEM_VIEWS: Record<Item, readonly ViewId[]> = {
  overview: ['project'],
  inbox: ['inbox'],
  tasks: ['kanban', 'list', 'graph'],
  // Its Timeline (ATM-817): the project's history and what's planned, on one time axis; a tab of its own (ATM-827)
  timeline: ['timeline'],
  reviews: ['reviews'],
  documents: ['documents'],
  analysis: ['progress', 'agents'],
};

/** Each of All projects' items' views (no Inbox or Documents, Hakan CR-135): the first is where the item opens */
export const ALL_ITEM_VIEWS: Partial<Record<Item, readonly OverviewTab[]>> = {
  overview: ['projects'],
  tasks: ['board', 'list'],
  // Its Timeline (ATM-818): each project's sprints and releases, under their open tasks summed; its own tab (ATM-827)
  timeline: ['timeline'],
  reviews: ['reviews'],
  analysis: ['progress', 'agents'],
};

/** The project view each of All projects' tabs is, every project's at once: its name and icon are that view's (the
 * board's id stays `board`, so /board links and saved tabs still work, T-266) */
const OVERVIEW_VIEW = {
  projects: 'project',
  board: 'kanban',
  list: 'list',
  progress: 'progress',
  agents: 'agents',
  timeline: 'timeline',
  reviews: 'reviews',
} as const satisfies Record<OverviewTab, ViewId>;

/** A tab's icon: one of the views' */
export type TabIcon = (typeof VIEW_ICONS)[ViewId];

const byView = <V>(of: Record<ViewId, V>): Record<OverviewTab, V> =>
  Object.fromEntries(Object.entries(OVERVIEW_VIEW).map(([tab, view]) => [tab, of[view]])) as Record<OverviewTab, V>;

/** All projects' tabs' names and icons: the views', but the board of every project's tasks is the Omniboard */
export const OVERVIEW_LABELS: Record<OverviewTab, string> = { ...byView(VIEW_LABELS), board: 'Omniboard' };
export const OVERVIEW_ICONS: Record<OverviewTab, TabIcon> = byView<TabIcon>(VIEW_ICONS);

/** A tab as a tab bar draws it */
export interface TabEntry<T extends string> {
  id: T;
  label: string;
  icon: TabIcon;
}

/** A tab of a project (`project`) or of All projects (`all`) as a tab bar draws it: its name and icon, looked up here
 * only (the tab bars, Settings ▸ Tabs) */
export function tabEntry(page: 'project', id: ViewId): TabEntry<ViewId>;
export function tabEntry(page: 'all', id: OverviewTab): TabEntry<OverviewTab>;
export function tabEntry(page: 'project' | 'all', id: string): TabEntry<string>;
export function tabEntry(page: 'project' | 'all', id: string): TabEntry<string> {
  return page === 'project'
    ? { id, label: VIEW_LABELS[id as ViewId], icon: VIEW_ICONS[id as ViewId] }
    : { id, label: OVERVIEW_LABELS[id as OverviewTab], icon: OVERVIEW_ICONS[id as OverviewTab] };
}

/** The item a project's view belongs to */
export function itemOfView(view: ViewId): Item {
  return (Object.keys(PROJECT_ITEM_VIEWS) as Item[]).find((item) => PROJECT_ITEM_VIEWS[item].includes(view))!;
}

/** The item one of All projects' views belongs to */
export function itemOfOverviewTab(tab: OverviewTab): Item {
  return (Object.keys(ALL_ITEM_VIEWS) as Item[]).find((item) => ALL_ITEM_VIEWS[item]!.includes(tab))!;
}

/** Whether `value` is one of a project's tabs */
export function isView(value: string | null | undefined): value is ViewId {
  return (VIEWS as readonly string[]).includes(value ?? '');
}

/** The view an address names; anything missing or unknown means the default view. */
export function viewOf(address: string): ViewId {
  const view = addressParams(address).get('view');
  return isView(view) ? view : DEFAULT_VIEW;
}

/** Whether the address names a view at all (a link that should win over the saved tab). */
export function namesView(address: string): boolean {
  return addressParams(address).has('view');
}

/** `address` on view `view`, keeping any other parameters. */
export function withView(address: string, view: ViewId): string {
  const params = addressParams(address);
  params.set('view', view);
  // The filters and the search (ATM-894) stay on the views they apply to, never another's (the Reviews list reads its
  // own `q` and `status`)
  if (!SPRINT_VIEWS.has(view)) for (const key of [...FILTER_GROUPS, 'q']) params.delete(key);
  return formatAddress(params);
}

/** The project page `view` of the project `address` shows, in its workspace, with nothing open over it and no query:
 * where a project's Overview links go (ATM-756) */
export function projectPage(address: string, view: ViewId): string {
  const from = addressParams(address);
  const params = new URLSearchParams();
  for (const key of ['workspace', 'project']) {
    const value = from.get(key);
    if (value !== null) params.set(key, value);
  }
  params.set('view', view);
  return formatAddress(params);
}

/** The neighbor of `value` in `values` for arrow-key navigation, wrapping around at the ends */
export function adjacent<T>(values: readonly T[], value: T, step: 1 | -1): T {
  const i = Math.max(0, values.indexOf(value));
  return values[(i + step + values.length) % values.length];
}
