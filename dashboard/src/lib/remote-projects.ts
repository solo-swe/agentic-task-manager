// A workspace's remote projects as projects of the page (docs/remote-projects-design.md §5.1, ATM-1039): each machine's
// workspace the workspace here lists from (all of its projects, or some), read through the machine, gives page
// projects under their own IDs (`<id>@<machine>`), named `ATM @ build-box` wherever a project's name shows. A machine
// that can't be read now keeps the projects the workspace names, as it last named them; all of a workspace's, which it
// can't know, wait for it.
import type { ConnectionState } from './api/machines';
import { remotePageId, type MachineOs, type RemoteHome } from './api/remote';
import { projectsFrom, type ProjectEntry, type RemoteProject } from './load';
import { linkDown, linkShow } from './machine-link';

/** One machine's workspace the workspace here lists from: every project of it, or these (their IDs there, with the
 * names the workspace file last gave them) */
export interface RemoteSource {
  machine: string;
  machineName: string;
  machineOs?: MachineOs;
  workspace: string;
  all: boolean;
  projects: { id: string; name: string | null }[];
}

/** The key a source is read and kept under */
export function sourceKey(source: Pick<RemoteSource, 'machine' | 'workspace'>): string {
  return `${source.machine} ${source.workspace}`;
}

/** The workspace's remote entries grouped by the machine's workspace they come from, in their order */
export function remoteSources(remote: readonly RemoteProject[]): RemoteSource[] {
  const sources = new Map<string, RemoteSource>();
  for (const entry of remote) {
    const key = sourceKey(entry);
    const source = sources.get(key) ?? {
      machine: entry.machine,
      machineName: entry.machineName,
      ...(entry.machineOs ? { machineOs: entry.machineOs } : {}),
      workspace: entry.workspace,
      all: false,
      projects: [],
    };
    if (entry.all) source.all = true;
    else if (entry.id && !source.projects.some((p) => p.id === entry.id))
      source.projects.push({ id: entry.id, name: entry.name });
    sources.set(key, source);
  }
  return [...sources.values()];
}

/** A project's name with its machine's: how a remote project reads wherever a project's name shows */
export function onMachine(name: string, machineName: string): string {
  return `${name} @ ${machineName}`;
}

/** A page project on another machine: where it is, besides what a local one has */
export type RemoteEntry = ProjectEntry & { home: RemoteHome };

/** Source `source`'s page projects, from `listed` (its workspace's projects as the machine lists them now; null when
 * it can't be read): those it names (all of them for a whole workspace), each under its page ID and marked with its
 * machine. Its logo isn't shown (an image is fetched by the page's own address, which reaches no machine) */
export function remoteEntries(source: RemoteSource, listed: unknown): RemoteEntry[] {
  const home = (project: string): RemoteHome => ({
    machine: source.machine,
    machineName: source.machineName,
    ...(source.machineOs ? { machineOs: source.machineOs } : {}),
    workspace: source.workspace,
    project,
  });
  const entry = (p: ProjectEntry): RemoteEntry => ({
    ...p,
    id: remotePageId(p.id, source.machine),
    name: onMachine(p.name, source.machineName),
    logo: null,
    home: home(p.id),
  });
  const named = (p: { id: string; name: string | null }, missing: boolean): ProjectEntry => ({
    id: p.id,
    name: p.name ?? p.id,
    path: '',
    missing,
    summary: null,
    worktrees: [],
  });
  if (listed === null) return source.projects.map((p) => entry(named(p, false)));
  const there = projectsFrom(listed);
  if (source.all) return there.map(entry);
  // One the machine no longer lists is missing, as a local project whose folder is gone
  return source.projects.map((p) => entry(there.find((t) => t.id === p.id) ?? named(p, true)));
}

/** Where page project `project` is, when it is on another machine */
export function homeOf(project: ProjectEntry): RemoteHome | undefined {
  return (project as Partial<RemoteEntry>).home;
}

/** A machine the views across projects leave out now (§5.4, ATM-1041), as its connection says: how many of the
 * projects it has, and why */
export interface AbsentMachine {
  machine: string;
  machineName: string;
  projects: number;
  why: 'connecting' | 'offline' | 'stopped';
}

/** The machines of `projects` whose connection isn't up (`stateOf`: each one's as last told; one never told is taken
 * as up, as a page takes it), in the order their projects come */
export function absentMachines(
  projects: readonly ProjectEntry[],
  stateOf: (machine: string) => ConnectionState | undefined,
): AbsentMachine[] {
  const absent = new Map<string, AbsentMachine>();
  for (const project of projects) {
    const home = homeOf(project);
    const state = home && stateOf(home.machine);
    if (!home || !state || !linkDown(state)) continue;
    const show = linkShow(state);
    const why = show === 'quiet' || show === 'approval' ? 'connecting' : show === 'away' ? 'offline' : 'stopped';
    const known = absent.get(home.machine);
    if (known) known.projects += 1;
    else absent.set(home.machine, { machine: home.machine, machineName: home.machineName, projects: 1, why });
  }
  return [...absent.values()];
}

/** `projects` without those on `absent`'s machines */
export function presentProjects(projects: readonly ProjectEntry[], absent: readonly AbsentMachine[]): ProjectEntry[] {
  const away = new Set(absent.map((a) => a.machine));
  return projects.filter((p) => !away.has(homeOf(p)?.machine ?? ''));
}

/** The machines left out `before` that aren't `now`: connected again, their projects' tasks to be asked for (a load
 * while they were out didn't) */
export function returnedMachines(before: readonly AbsentMachine[], now: readonly AbsentMachine[]): string[] {
  const still = new Set(now.map((a) => a.machine));
  return before.map((a) => a.machine).filter((machine) => !still.has(machine));
}

const WHY: Record<AbsentMachine['why'], string> = {
  connecting: 'connecting',
  offline: 'offline',
  stopped: 'not connected',
};

/** The line a view across projects says of a machine it leaves out: `home-server’s 2 projects aren’t shown: offline` */
export function absentLine(absent: AbsentMachine): string {
  const what = absent.projects === 1 ? 'project isn’t' : 'projects aren’t';
  return `${absent.machineName}’s ${absent.projects} ${what} shown: ${WHY[absent.why]}`;
}
