// Choosing a machine's projects for a workspace here (docs/remote-projects-design.md §3.4, ATM-1038): the app's
// answer read (atm on the machine's workspaces, each with its projects, those the workspace lists marked), what the
// user picked, and the additions it makes: all of a machine's workspace (now and later), or some of its projects.
import type { MachineWorkspace } from '$generated/api';
import type { PickedRemoteProject } from './api/machines';

/** What a machine's workspace is called: its name there, else its ID */
export function serverWorkspaceName(workspace: MachineWorkspace): string {
  return workspace.name ?? workspace.id;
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
export interface RemoteChoice {
  serverWorkspace: string;
  name: string;
  projects: PickedRemoteProject[] | null;
}

/** The additions `picks` makes, in the catalog's order: a workspace taken whole that the workspace here doesn't list
 * whole yet, and the projects picked of each other one that it doesn't list yet */
export function additionsOf(catalog: readonly MachineWorkspace[], picks: ProjectPicks): RemoteChoice[] {
  return catalog.flatMap((w): RemoteChoice[] => {
    if (w.all_listed) return [];
    const name = serverWorkspaceName(w);
    if (picks.all.has(w.id)) return [{ serverWorkspace: w.id, name, projects: null }];
    const picked = picks.projects.get(w.id);
    const projects = w.projects
      .filter((p) => !p.listed && picked?.has(p.id))
      .map(({ id, name, path }) => ({ id, name, path }));
    return projects.length ? [{ serverWorkspace: w.id, name, projects }] : [];
  });
}

const plural = (n: number) => `${n} project${n === 1 ? '' : 's'}`;

/** The Add button's label for `additions`: how many projects, and the workspaces taken whole */
export function addLabel(additions: readonly RemoteChoice[]): string {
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
