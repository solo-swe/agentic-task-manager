// The user's customization (docs/ui-simplification-design.md §5.1, ATM-903): which tabs each view shows, in which
// order. A view is every tab it can have, each shown or not, in the user's order: the default project view, the All
// Projects view, and a project's own (none until the user gives it one). One at least is always shown. atm keeps it
// (api/customization.ts); what it answers, or the page's own copy, is read here as atm reads it: a tab this dashboard
// doesn't know left out, one it lacks added hidden at the end, a view showing nothing its default.
import type { OverviewTab } from './address';
import { ALL_TABS, PROJECT_TABS, type ViewId } from './tabs';

export interface ViewTab<T extends string = string> {
  tab: T;
  shown: boolean;
}

export type ProjectView = ViewTab<ViewId>[];
export type AllProjectsView = ViewTab<OverviewTab>[];

export interface Customization {
  /** The tabs every project shows, unless it has its own view */
  project_view: ProjectView;
  /** All Projects' tabs */
  all_projects_view: AllProjectsView;
  /** All Projects' Overview shows its timeline strip */
  timeline_strip: boolean;
  /** The projects with a view of their own, by workspace and project */
  project_views: Record<string, Record<string, ProjectView>>;
}

/** Which view: the default project view, All Projects', or one project's own */
export type ViewChoice =
  { kind: 'default' } | { kind: 'all' } | { kind: 'project'; workspace: string; project: string };

const viewOf = <T extends string>(known: readonly T[], shown: readonly T[]): ViewTab<T>[] =>
  known.map((tab) => ({ tab, shown: shown.includes(tab) }));

/** A new user's (§5.1): projects show Kanban only, All Projects its Overview only, without the timeline strip */
export function defaultCustomization(): Customization {
  return {
    project_view: viewOf(PROJECT_TABS, ['kanban']),
    all_projects_view: viewOf(ALL_TABS, ['projects']),
    timeline_strip: false,
    project_views: {},
  };
}

/** Show everything (§5.4): every tab of every view, in the default order, and the timeline strip; no project's own
 * view */
export function everything(): Customization {
  return {
    project_view: viewOf(PROJECT_TABS, PROJECT_TABS),
    all_projects_view: viewOf(ALL_TABS, ALL_TABS),
    timeline_strip: true,
    project_views: {},
  };
}

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);

/** `stored` against the tabs `known`: each known one it has, once, in its order, then those it lacks, hidden; null
 * when it shows none of them */
function resolved<T extends string>(stored: unknown, known: readonly T[]): ViewTab<T>[] | null {
  if (!Array.isArray(stored)) return null;
  const view: ViewTab<T>[] = [];
  for (const entry of stored) {
    if (!isObject(entry) || typeof entry.shown !== 'boolean') continue;
    const tab = entry.tab as T;
    if (known.includes(tab) && !view.some((t) => t.tab === tab)) view.push({ tab, shown: entry.shown });
  }
  for (const tab of known) if (!view.some((t) => t.tab === tab)) view.push({ tab, shown: false });
  return view.some((t) => t.shown) ? view : null;
}

/** `value` (atm's answer, or the page's copy) read as a customization: what isn't one is the defaults' */
export function readCustomization(value: unknown): Customization {
  const defaults = defaultCustomization();
  const stored = isObject(value) ? value : {};
  const projectViews: Customization['project_views'] = {};
  for (const [workspace, projects] of Object.entries(isObject(stored.project_views) ? stored.project_views : {})) {
    if (!isObject(projects)) continue;
    for (const [project, view] of Object.entries(projects)) {
      const own = resolved(view, PROJECT_TABS);
      if (own) (projectViews[workspace] ??= {})[project] = own;
    }
  }
  return {
    project_view: resolved(stored.project_view, PROJECT_TABS) ?? defaults.project_view,
    all_projects_view: resolved(stored.all_projects_view, ALL_TABS) ?? defaults.all_projects_view,
    timeline_strip: typeof stored.timeline_strip === 'boolean' ? stored.timeline_strip : defaults.timeline_strip,
    project_views: projectViews,
  };
}

/** The tabs a view shows, in its order */
export function shownTabs<T extends string>(view: readonly ViewTab<T>[]): T[] {
  return view.filter((t) => t.shown).map((t) => t.tab);
}

/** Project `project` of `workspace`'s own view; null while it uses the default one */
export function ownView(c: Customization, workspace: string, project: string): ProjectView | null {
  return c.project_views[workspace]?.[project] ?? null;
}

/** The view project `project` of `workspace` shows: its own, else the default project view */
export function projectView(c: Customization, workspace: string, project: string): ProjectView {
  return ownView(c, workspace, project) ?? c.project_view;
}

/** The view `choice` names, as `c` has it (a project without its own: the default one's) */
export function viewFor(c: Customization, choice: ViewChoice): ViewTab[] {
  if (choice.kind === 'default') return c.project_view;
  if (choice.kind === 'all') return c.all_projects_view;
  return projectView(c, choice.workspace, choice.project);
}

/** `c` with the view `choice` names being `view` (a project's: its own from now on) */
export function withView(c: Customization, choice: ViewChoice, view: ViewTab[]): Customization {
  if (choice.kind === 'default') return { ...c, project_view: view as ProjectView };
  if (choice.kind === 'all') return { ...c, all_projects_view: view as AllProjectsView };
  const projects = { ...(c.project_views[choice.workspace] ?? {}), [choice.project]: view as ProjectView };
  return { ...c, project_views: { ...c.project_views, [choice.workspace]: projects } };
}

/** `c` with project `project` of `workspace` on the default project view (`own` false), or on its own, starting as a
 * copy of the default one (`own` true) */
export function withOwnView(c: Customization, workspace: string, project: string, own: boolean): Customization {
  if (own)
    return ownView(c, workspace, project)
      ? c
      : withView(c, { kind: 'project', workspace, project }, [...c.project_view]);
  const projects = { ...(c.project_views[workspace] ?? {}) };
  delete projects[project];
  const views = { ...c.project_views };
  if (Object.keys(projects).length) views[workspace] = projects;
  else delete views[workspace];
  return { ...c, project_views: views };
}

/** `view` with `tab` shown or hidden; unchanged when that would hide its last shown tab (one always stays) */
export function toggled<T extends string>(view: readonly ViewTab<T>[], tab: T, shown: boolean): ViewTab<T>[] {
  if (!shown && shownTabs(view).every((t) => t === tab)) return [...view];
  return view.map((t) => (t.tab === tab ? { ...t, shown } : t));
}

/** Whether `tab` is `view`'s last shown tab, which can't be hidden */
export function isLastShown<T extends string>(view: readonly ViewTab<T>[], tab: T): boolean {
  const shown = shownTabs(view);
  return shown.length === 1 && shown[0] === tab;
}

/** `view` with `tab` moved by `step` places (⌥↑ is -1), kept within it */
export function moved<T extends string>(view: readonly ViewTab<T>[], tab: T, step: number): ViewTab<T>[] {
  const from = view.findIndex((t) => t.tab === tab);
  if (from < 0) return [...view];
  const to = Math.max(0, Math.min(view.length - 1, from + step));
  const next = [...view];
  const [entry] = next.splice(from, 1);
  next.splice(to, 0, entry);
  return next;
}

/** `view` with `tab` moved to just before `before` (dropped there), or to the end without one */
export function movedBefore<T extends string>(view: readonly ViewTab<T>[], tab: T, before: T | null): ViewTab<T>[] {
  if (tab === before) return [...view];
  const entry = view.find((t) => t.tab === tab);
  if (!entry) return [...view];
  const rest = view.filter((t) => t.tab !== tab);
  const at = before === null ? rest.length : rest.findIndex((t) => t.tab === before);
  rest.splice(at < 0 ? rest.length : at, 0, entry);
  return rest;
}

/** The view that sets project `project` of `workspace`'s tabs: its own, else the default project view */
export function choiceOf(c: Customization, workspace: string, project: string): ViewChoice {
  return ownView(c, workspace, project) ? { kind: 'project', workspace, project } : { kind: 'default' };
}

/** `c` with `tab` shown in the view `choice` names, after the tabs it shows: the visiting tab's Add to my tabs (§2.3) */
export function withTabAdded(c: Customization, choice: ViewChoice, tab: string): Customization {
  const others = viewFor(c, choice).filter((t) => t.tab !== tab);
  const lastShown = others.reduce((last, t, at) => (t.shown ? at : last), -1);
  others.splice(lastShown + 1, 0, { tab, shown: true });
  return withView(c, choice, others);
}

/** `tab` when `view` shows it, else the first tab it shows: where a page opens when its address names no tab */
export function shownOr<T extends string>(view: readonly ViewTab<T>[], tab: T | null): T {
  const shown = shownTabs(view);
  return tab !== null && shown.includes(tab) ? tab : (shown[0] ?? view[0].tab);
}

/** A page's row of tabs (§2.3): those its view shows, then `current` when the view hides it (a link to it), marked
 * as visiting */
export function rowOf<T extends string>(view: readonly ViewTab<T>[], current: T): { tabs: T[]; visiting: T | null } {
  const tabs = shownTabs(view);
  if (tabs.includes(current)) return { tabs, visiting: null };
  return { tabs: [...tabs, current], visiting: current };
}
