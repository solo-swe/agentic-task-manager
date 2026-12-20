// A place's name, from its address (ATM-686): what a back button says it goes back to ("← Board", "← ATM-12",
// "← All reviews"). What is open over a page names it first (a task's details, a document), then a review, then the
// page itself.
import {
  addressParams,
  itemOf,
  namesHelp,
  namesNewTab,
  namesSettings,
  namesWorkspaces,
  OVERVIEW_TABS,
  reviewOf,
  taskPageOf,
  type Item,
  type OverviewTab,
} from './address';
import { ITEM_ICONS, itemOfView, tabEntry, VIEWS, type ViewId } from './tabs';

/** The sidebar's items, as the sidebar and the tabs' titles name them (docs/sidebar-overhaul-design.md §1) */
export const ITEM_NAMES: Record<Item, string> = {
  overview: 'Overview',
  inbox: 'Inbox',
  tasks: 'Tasks',
  timeline: 'Timeline',
  reviews: 'Code Reviews',
  documents: 'Documents',
  analysis: 'Analysis',
};

/** How a tab names its project: its key, else its name (api/projects lists both) */
export interface ProjectNaming {
  key?: string | null;
  name: string;
  /** The machine it is on, as the user calls it, for a remote project (ATM-1039): its name may say it already */
  machine?: string;
}

/** A scope's name cut to this many characters, when it has no key */
const SCOPE_MAX = 16;

/** A tab's scope (docs/sidebar-overhaul-design.md §3, ATM-754): the project's key (`ATM`), else its name cut to 16
 * characters (its ID while the projects aren't listed); All projects is `All`. A remote project's, its machine's
 * mark after it, whole (`ATM @ build-box`, docs/remote-projects-design.md §5.1) */
export function scopeName(id: string | null, project: ProjectNaming | undefined): string {
  if (id === null) return 'All';
  const mark = project?.machine ? ` @ ${project.machine}` : '';
  const key = project?.key?.trim();
  if (key) return `${key}${mark}`;
  let name = project?.name.trim() || id;
  if (mark && name.endsWith(mark)) name = name.slice(0, -mark.length);
  return `${name.length > SCOPE_MAX ? `${name.slice(0, SCOPE_MAX - 1)}…` : name}${mark}`;
}

/** A tab's title and icon (ATM-754) */
export interface TabTitle {
  title: string;
  icon: (typeof ITEM_ICONS)[Item] | 'plus' | 'layout-grid' | 'settings' | 'info';
}

/**
 * The title of a tab showing `address` (docs/sidebar-overhaul-design.md §3, ATM-754): `<scope> - <item>` with the
 * item's icon (`ATM - Tasks`, `All - Code Reviews`). A review or a document open in the tab names itself instead
 * (`ATM - CR-134`, `ATM - sidebar-overhaul-design.md`), keeping the item's icon; `/new` is *New Tab*, and
 * `/workspaces` *Workspaces* (ATM-844), `/settings` *Settings* and `/help` *Help* (ATM-964), none of a project or of
 * All. The landing page (`/`) is All's Overview.
 * `project` names a project by its ID. `first` is the tab a project's address naming none opens on (the first its view
 * shows, `firstProjectTab`): the title names its item, as the page shows it (ATM-1122); without it, the Overview.
 */
export function tabTitle(
  address: string,
  project: (id: string) => ProjectNaming | undefined,
  first?: ViewId,
): TabTitle {
  if (namesNewTab(address)) return { title: 'New Tab', icon: 'plus' };
  if (namesWorkspaces(address)) return { title: 'Workspaces', icon: 'layout-grid' };
  // Settings and Help (ATM-964), pages of their own, of no project
  if (namesSettings(address)) return { title: 'Settings', icon: 'settings' };
  if (namesHelp(address)) return { title: 'Help', icon: 'info' };
  const params = addressParams(address);
  const id = params.get('project');
  const scope = scopeName(id, id === null ? undefined : project(id));
  const opensOnFirst = id !== null && first !== undefined && !params.has('view');
  const item = opensOnFirst ? itemOfView(first) : (itemOf(address) ?? 'overview');
  const icon = ITEM_ICONS[item];
  const doc = params.get('doc');

  // A task's own page (ATM-805): its key, which names its project (Hakan, CR-228: `ATM-756`, not `ATM - Tasks`)
  const task = taskPageOf(address);
  if (task) return { title: task, icon };
  // The file's name, without a link's lines or text (`docs/x.md#L4-L9`); a document's own page too (ATM-806)
  const file = (doc ?? (params.get('view') === 'documents' ? params.get('docpage') : null))
    ?.split('#')[0]
    .split('/')
    .filter(Boolean)
    .at(-1);
  if (file) return { title: `${scope} - ${file}`, icon };
  const review = reviewOf(address).review;
  if (review) return { title: `${scope} - ${review}`, icon };
  return { title: `${scope} - ${ITEM_NAMES[item]}`, icon };
}

/** What `address` shows, in a word or two */
export function placeName(address: string): string {
  const params = addressParams(address);
  const task = params.get('task');
  if (task) return task;
  if (params.has('doc')) return 'Document';
  const review = params.get('review');
  if (review) return review;
  // A page's tab, as its tab bar names it (tabEntry): a project without a tab (or one it doesn't know) opens on its
  // Kanban (ATM-902), All Projects on its Overview
  const view = params.get('view') ?? '';
  if (params.has('project'))
    return tabEntry('project', VIEWS.includes(view as ViewId) ? (view as ViewId) : 'kanban').label;
  return tabEntry('all', OVERVIEW_TABS.includes(view as OverviewTab) ? (view as OverviewTab) : 'projects').label;
}
