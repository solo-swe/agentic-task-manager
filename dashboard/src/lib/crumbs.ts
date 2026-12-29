import { addressParams, formatAddress, helpPage, isOverviewTab, settingsPage } from './address';
import type { ProjectEntry, WorkspaceEntry } from './load';
import { OVERVIEW_LABELS, VIEW_LABELS, VIEWS, type ViewId } from './tabs';

/** The zoom shell's levels (docs/zoom-shell-design.md §2), top first, and `page` for a page outside them (Settings,
 * Help, the new tab) */
export const LEVELS = ['workspaces', 'workspace', 'project', 'view', 'item', 'page'] as const;
export type Level = (typeof LEVELS)[number];

/** One crumb of the bar: its level, what it says, and where its click goes (none for an item: it is where you are) */
export interface Crumb {
  level: Level;
  label: string;
  address: string | null;
}

/** What the user has that the crumbs are named from: every workspace, and the current workspace's projects */
export interface CrumbSources {
  workspaces: readonly Pick<WorkspaceEntry, 'id' | 'name'>[];
  projects: readonly Pick<ProjectEntry, 'id' | 'name'>[];
  /** The title of the document a document's page shows, once loaded; its file's name until then */
  documentTitle?: string | null;
}

const APP_MARK = 'atm';
const ALL_PROJECTS = 'All projects';
const DEFAULT_WORKSPACE = 'default';
const TASK_VIEW: ViewId = 'kanban';

const isView = (value: string): value is ViewId => VIEWS.includes(value as ViewId);

function addressIn(workspace: string | null, page: Record<string, string>): string {
  const params = new URLSearchParams(workspace ? { workspace } : {});
  for (const [key, value] of Object.entries(page)) params.set(key, value);
  return formatAddress(params);
}

function itemLabel(params: URLSearchParams, sources: CrumbSources): string | null {
  const review = params.get('review');
  if (params.get('view') === 'reviews' && review) return review;
  const task = params.get('taskpage');
  if (params.get('view') === 'tasks' && task) return task;
  const doc = params.get('docpage');
  if (params.get('view') === 'documents' && doc) return sources.documentTitle || doc.split('/').at(-1) || doc;
  return null;
}

/** The crumbs of the page `address` shows (§2, §3): the app mark first, always, opening the highest level that holds a
 * choice; the workspace's only with several workspaces; then the project (or All projects), the view and the item, as
 * deep as the address goes. Settings, Help and the new tab are the mark and the page */
export function crumbsOf(address: string, sources: CrumbSources): Crumb[] {
  const params = addressParams(address);
  const workspace = params.get('workspace');
  const several = sources.workspaces.length > 1;
  const workspacePage = addressIn(workspace, { overview: '', view: 'projects' });
  const crumbs: Crumb[] = [
    { level: several ? 'workspaces' : 'workspace', label: APP_MARK, address: several ? '/workspaces' : workspacePage },
  ];
  if (params.has('workspaces')) return crumbs;
  if (params.has('settings')) return [...crumbs, { level: 'page', label: 'Settings', address: settingsPage() }];
  if (params.has('help')) return [...crumbs, { level: 'page', label: 'Help', address: helpPage() }];
  if (params.has('new')) return [...crumbs, { level: 'page', label: 'New tab', address: '/new' }];
  if (several) {
    const id = workspace ?? DEFAULT_WORKSPACE;
    const named = sources.workspaces.find((w) => w.id === id);
    crumbs.push({ level: 'workspace', label: named?.name || id, address: workspacePage });
  }
  const project = params.get('project');
  const view = params.get('view');
  if (project) {
    const named = sources.projects.find((p) => p.id === project);
    crumbs.push({ level: 'project', label: named?.name || project, address: addressIn(workspace, { project }) });
    if (!view) return crumbs;
    const shown = view === 'tasks' ? TASK_VIEW : view;
    crumbs.push({
      level: 'view',
      label: isView(shown) ? VIEW_LABELS[shown] : shown,
      address: addressIn(workspace, { project, view: shown }),
    });
    const item = itemLabel(params, sources);
    if (item !== null) crumbs.push({ level: 'item', label: item, address: null });
    return crumbs;
  }
  const allLevel = addressIn(workspace, { all: '' });
  if (params.has('all')) return [...crumbs, { level: 'project', label: ALL_PROJECTS, address: allLevel }];
  if (params.has('overview') && view !== 'projects' && isOverviewTab(view)) {
    return [
      ...crumbs,
      { level: 'project', label: ALL_PROJECTS, address: allLevel },
      { level: 'view', label: OVERVIEW_LABELS[view], address: addressIn(workspace, { overview: '', view }) },
    ];
  }
  return crumbs;
}

/** The address one level up from `address` (what Backspace goes to): the crumb before the last; none at the top */
export function levelUp(address: string, sources: CrumbSources): string | null {
  const crumbs = crumbsOf(address, sources);
  return crumbs.length > 1 ? crumbs[crumbs.length - 2].address : null;
}
