import { placeAddress, type Place, type Scope } from './address';
import { ITEM_VIEW } from './crumbs';

/** A project of the workspace, as the switcher numbers it: its ID, its name, and what in it needs you, a line each */
export interface SwitcherProject {
  id: string;
  name: string;
  needs: readonly string[];
}

/** One entry of the switcher: its number (0 All projects, then each project), what it says, what needs you there (a
 * line each, its badge counting them), where its click goes, and whether it is where you are */
export interface SwitcherEntry {
  number: number;
  label: string;
  needs: readonly string[];
  address: string;
  current: boolean;
}

/** The switcher's entries: All projects and the first projects in the bar, the rest in its `…` menu */
export interface SwitcherEntries {
  bar: SwitcherEntry[];
  more: SwitcherEntry[];
}

/** The views a project's pages and All projects' pages show, in their order: what the switcher keeps, else the first */
export interface ShownViews {
  project: readonly string[];
  all: readonly string[];
}

/** Whether the zoom shell is showing pages, or walking what needs you in queue mode */
export type ShellMode = 'pages' | 'queue';

/** At most this many projects in the bar (Hakan, ATM-1412) */
export const BAR_PROJECTS = 5;
const ALL_PROJECTS = 'All projects';

const ALL_VIEW_OF: Record<string, string> = {
  project: 'projects',
  kanban: 'board',
  list: 'list',
  progress: 'progress',
  agents: 'agents',
  timeline: 'timeline',
  reviews: 'reviews',
};
const PROJECT_VIEW_OF: Record<string, string> = Object.fromEntries(
  Object.entries(ALL_VIEW_OF).map(([project, all]) => [all, project]),
);

function scopeAndViewOf(place: Place): { scope: Scope; view: string | null } | null {
  if (place.level === 'project') return { scope: place.scope, view: null };
  if (place.level === 'view') return { scope: place.scope, view: place.view };
  if (place.level === 'item')
    return { scope: { kind: 'project', id: place.project }, view: ITEM_VIEW[place.item.kind] };
  return null;
}

const viewsOf = (scope: Scope, views: ShownViews) => (scope.kind === 'all' ? views.all : views.project);

function counterpartView(view: string, from: Scope, to: Scope, views: ShownViews): string | null {
  const same = from.kind === to.kind ? view : (to.kind === 'all' ? ALL_VIEW_OF : PROJECT_VIEW_OF)[view];
  return same && viewsOf(to, views).includes(same) ? same : (viewsOf(to, views)[0] ?? null);
}

function entryAddress(workspace: string, to: Scope, place: Place, views: ShownViews): string {
  const shown = scopeAndViewOf(place);
  const view = !shown
    ? (viewsOf(to, views)[0] ?? null)
    : shown.view === null
      ? null
      : counterpartView(shown.view, shown.scope, to, views);
  return view === null
    ? placeAddress({ level: 'project', workspace, scope: to })
    : placeAddress({ level: 'view', workspace, scope: to, view });
}

/**
 * The switcher of the page `place` shows in `workspace` (docs/zoom-shell-design.md §5, step 2): `0` All projects, then
 * the workspace's projects in their order, numbered from 1, each with what needs you in it; the first five in the bar,
 * the rest in its `…` menu. An entry keeps the view (Kanban to Kanban, All projects' Omniboard to a project's Kanban,
 * a project's level to another's), else opens the first. None under two projects, on the workspace's and Workspaces
 * pages, and in queue mode.
 */
export function switcherEntries(
  place: Place,
  workspace: string,
  projects: readonly SwitcherProject[],
  views: ShownViews,
  mode: ShellMode,
): SwitcherEntries | null {
  if (projects.length < 2 || mode === 'queue' || place.level === 'workspace' || place.level === 'workspaces')
    return null;
  const at = scopeAndViewOf(place)?.scope ?? null;
  const all: SwitcherEntry = {
    number: 0,
    label: ALL_PROJECTS,
    needs: projects.flatMap((p) => p.needs.map((line) => `${p.name}: ${line}`)),
    address: entryAddress(workspace, { kind: 'all' }, place, views),
    current: at?.kind === 'all',
  };
  const entries = projects.map((p, i) => ({
    number: i + 1,
    label: p.name,
    needs: p.needs,
    address: entryAddress(workspace, { kind: 'project', id: p.id }, place, views),
    current: at?.kind === 'project' && at.id === p.id,
  }));
  return { bar: [all, ...entries.slice(0, BAR_PROJECTS)], more: entries.slice(BAR_PROJECTS) };
}
