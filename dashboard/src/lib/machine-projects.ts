// Choosing a machine's projects for a workspace here (docs/remote-projects-design.md §3.4, ATM-1038): the app's
// answer read (atm on the machine's workspaces, each with its projects, those the workspace lists marked), what the
// user picked, and the additions it makes: all of a machine's workspace (now and later), or some of its projects.
import type { PickedRemoteProject } from './api/machines';

/** One of the machine's projects, as its atm lists it */
export interface MachineProject {
  id: string;
  name: string;
  key: string | null;
  /** Its folder on the machine */
  path: string;
  /** Its folder is gone there */
  missing: boolean;
  /** The workspace here lists it already */
  listed: boolean;
}

/** One of the machine's workspaces, with its projects */
export interface MachineWorkspace {
  id: string;
  name: string;
  /** The workspace here lists all of it already */
  allListed: boolean;
  projects: MachineProject[];
}

const text = (v: unknown): string | null => (typeof v === 'string' && v ? v : null);
const records = (v: unknown): Record<string, unknown>[] =>
  Array.isArray(v) ? v.filter((e): e is Record<string, unknown> => !!e && typeof e === 'object') : [];

/** The machine's workspaces in the app's answer (`{workspaces: [{id, name, all_listed, projects: [...]}]}`), read
 * leniently: a workspace or a project without an ID, or a project without a folder, is left out; a name is its ID
 * without one */
export function catalogOf(answer: unknown): MachineWorkspace[] {
  const workspaces = records((answer as { workspaces?: unknown } | null)?.workspaces);
  return workspaces.flatMap((w) => {
    const id = text(w.id);
    if (!id) return [];
    const projects = records(w.projects).flatMap((p) => {
      const pid = text(p.id);
      const path = text(p.path);
      if (!pid || !path) return [];
      return [
        {
          id: pid,
          name: text(p.name) ?? pid,
          key: text(p.key),
          path,
          missing: p.missing === true,
          listed: p.listed === true,
        },
      ];
    });
    return [{ id, name: text(w.name) ?? id, allListed: w.all_listed === true, projects }];
  });
}

/** What the user picked: the machine's workspaces taken whole, and the projects picked in each of the others */
export interface ProjectPicks {
  /** By the machine's workspace ID */
  all: ReadonlySet<string>;
  /** By the machine's workspace ID, the IDs of its projects picked */
  projects: ReadonlyMap<string, ReadonlySet<string>>;
}

export const NO_PICKS: ProjectPicks = { all: new Set(), projects: new Map() };

/** `picks` with the machine's workspace `workspace` taken whole, or no longer */
export function pickAll(picks: ProjectPicks, workspace: string, on: boolean): ProjectPicks {
  const all = new Set(picks.all);
  if (on) all.add(workspace);
  else all.delete(workspace);
  return { all, projects: picks.projects };
}

/** `picks` with project `project` of the machine's workspace `workspace` picked, or no longer */
export function pickProject(picks: ProjectPicks, workspace: string, project: string, on: boolean): ProjectPicks {
  const projects = new Map(picks.projects);
  const picked = new Set(projects.get(workspace));
  if (on) picked.add(project);
  else picked.delete(project);
  projects.set(workspace, picked);
  return { all: picks.all, projects };
}

/** One addition to make: all of the machine's workspace `serverWorkspace` (`projects` null), or those projects */
export interface RemoteAddition {
  serverWorkspace: string;
  name: string;
  projects: PickedRemoteProject[] | null;
}

/** The additions `picks` makes, in the catalog's order: a workspace taken whole that the workspace here doesn't list
 * whole yet, and the projects picked of each other one that it doesn't list yet */
export function additionsOf(catalog: readonly MachineWorkspace[], picks: ProjectPicks): RemoteAddition[] {
  return catalog.flatMap((w): RemoteAddition[] => {
    if (w.allListed) return [];
    if (picks.all.has(w.id)) return [{ serverWorkspace: w.id, name: w.name, projects: null }];
    const picked = picks.projects.get(w.id);
    const projects = w.projects
      .filter((p) => !p.listed && picked?.has(p.id))
      .map(({ id, name, path }) => ({ id, name, path }));
    return projects.length ? [{ serverWorkspace: w.id, name: w.name, projects }] : [];
  });
}

const plural = (n: number) => `${n} project${n === 1 ? '' : 's'}`;

/** The Add button's label for `additions`: how many projects, and the workspaces taken whole */
export function addLabel(additions: readonly RemoteAddition[]): string {
  const whole = additions.filter((a) => a.projects === null).map((a) => a.name);
  const some = additions.reduce((n, a) => n + (a.projects?.length ?? 0), 0);
  if (!whole.length) return some ? `Add ${plural(some)}` : 'Add';
  const all = `Add all of ${whole.join(', ')}`;
  return some ? `${all} and ${plural(some)}` : all;
}

/** The picker's last line, always shown, and in place of the list on a machine with no projects (Hakan, CR-382) */
export function unlistedHint(machine: string): string {
  return `Don’t see your project? Run atm db migrate once in its folder on ${machine}.`;
}

/** Why a project isn't listed: its tooltip */
export function unlistedWhy(machine: string): string {
  return (
    `atm on ${machine} lists only the projects it has met there. A clone nobody ran atm in yet is missing until ` +
    'atm db migrate runs once in its folder (atm db init for a folder with no tasks yet). The app doesn’t create ' +
    'projects on another machine.'
  );
}
