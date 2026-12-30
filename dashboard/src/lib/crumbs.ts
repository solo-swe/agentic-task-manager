import { placeAddress, placeOf, workspaceOf, type PageItem, type Place, type Scope } from './address';
import type { ProjectEntry, WorkspaceEntry } from './load';
import { OVERVIEW_LABELS, VIEW_LABELS, type ViewId } from './tabs';

/** The zoom shell's levels (docs/zoom-shell-design.md §2), top first, and `page` for a page outside them (Settings,
 * Help, the new tab) */
export type Level = Place['level'];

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
const PAGE_LABELS = { settings: 'Settings', help: 'Help', new: 'New tab' } as const;
/** The view an item's page is under: its crumb's, and what the switcher keeps */
export const ITEM_VIEW: Record<PageItem['kind'], ViewId> = { task: 'kanban', review: 'reviews', document: 'documents' };

const crumb = (place: Place, label: string): Crumb => ({ level: place.level, label, address: placeAddress(place) });

function viewLabel(scope: Scope, view: string): string {
  const labels: Record<string, string> = scope.kind === 'all' ? OVERVIEW_LABELS : VIEW_LABELS;
  return labels[view] ?? view;
}

function itemLabel(item: PageItem, sources: CrumbSources): string {
  if (item.kind === 'task') return item.key;
  if (item.kind === 'review') return item.id;
  return sources.documentTitle || item.path.split('/').at(-1) || item.path;
}

/** The crumbs of the page `address` shows (§2, §3): the app mark first, always, opening the highest level that holds a
 * choice; the workspace's only with several workspaces; then the project (or All projects), the view and the item, as
 * deep as the address goes. With one workspace of one project the mark is that project's level and the project has no
 * crumb of its own: a first user sees no workspace and no projects to choose from (ATM-1411). Settings, Help and the
 * new tab are the mark and the page */
export function crumbsOf(address: string, sources: CrumbSources): Crumb[] {
  const place = placeOf(address);
  const workspace = 'workspace' in place ? place.workspace : workspaceOf(address);
  const several = sources.workspaces.length > 1;
  const only = !several && sources.projects.length === 1 ? sources.projects[0].id : null;
  const workspacePlace: Place = { level: 'workspace', workspace };
  const top: Place = several
    ? { level: 'workspaces' }
    : only !== null
      ? { level: 'project', workspace, scope: { kind: 'project', id: only } }
      : workspacePlace;
  const crumbs = [crumb(top, APP_MARK)];
  if (place.level === 'workspaces') return crumbs;
  if (place.level === 'page') return [...crumbs, crumb(place, PAGE_LABELS[place.page])];
  if (several) {
    const named = sources.workspaces.find((w) => w.id === workspace);
    crumbs.push(crumb(workspacePlace, named?.name || workspace));
  }
  if (place.level === 'workspace') return crumbs;
  const scope: Scope = place.level === 'item' ? { kind: 'project', id: place.project } : place.scope;
  const projectName =
    scope.kind === 'all' ? ALL_PROJECTS : sources.projects.find((p) => p.id === scope.id)?.name || scope.id;
  if (!(scope.kind === 'project' && scope.id === only))
    crumbs.push(crumb({ level: 'project', workspace, scope }, projectName));
  if (place.level === 'project') return crumbs;
  const view = place.level === 'item' ? ITEM_VIEW[place.item.kind] : place.view;
  crumbs.push(crumb({ level: 'view', workspace, scope, view }, viewLabel(scope, view)));
  if (place.level === 'item') crumbs.push({ level: 'item', label: itemLabel(place.item, sources), address: null });
  return crumbs;
}

/** The address one level up from `address` (what Backspace goes to): the crumb before the last; none at the top */
export function levelUp(address: string, sources: CrumbSources): string | null {
  const crumbs = crumbsOf(address, sources);
  return crumbs.length > 1 ? crumbs[crumbs.length - 2].address : null;
}
