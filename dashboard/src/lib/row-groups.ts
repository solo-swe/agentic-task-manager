// The sidebar's Projects rows grouped by machine (ATM-1092, as herdr groups them): this machine's projects first, then
// a header per machine with its projects under it. A row moves only within its group: a local project among the local
// ones, a remote one among the projects of its machine's workspace, the entries the workspace file keeps in order
// (docs/remote-projects-design.md §2.2). The rows of all of a machine workspace's projects follow the machine's own
// order, so they don't move.
import type { MachineOs } from '$generated/api';
import { ALL_PROJECTS_ROW } from './app-tabs.svelte';
import type { RemoteHome } from './api/remote';
import type { RemoteProject } from './load';

/** Where page project `id` is when it is a remote one (`remoteHome`) */
export type HomeOf = (id: string) => RemoteHome | undefined;

/** A machine's header: its ID, its name and its system's icon */
export interface MachineHeader {
  id: string;
  name: string;
  icon: MachineIcon;
}

/** The icons a machine's header has, by its system */
export type MachineIcon = 'apple' | 'grid-2x2' | 'square-terminal' | 'server';

/** The icon of a machine running `os`: macOS's apple, Windows's four panes, Linux's terminal, and a server while it
 * hasn't said (the user's choice, ATM-1092) */
export function machineIcon(os: MachineOs | undefined): MachineIcon {
  switch (os) {
    case 'macos':
      return 'apple';
    case 'windows':
      return 'grid-2x2';
    case 'linux':
      return 'square-terminal';
    default:
      return 'server';
  }
}

/** The machine whose header goes above row `index` of `homes` (as shown, local projects first and each machine's
 * together, as the workspace keeps them): the machine of a remote row whose row above is of another machine or local;
 * none for any other row */
export function machineHeader(homes: readonly string[], index: number, homeOf: HomeOf): MachineHeader | null {
  const id = homes[index];
  const home = id === undefined || id === ALL_PROJECTS_ROW ? undefined : homeOf(id);
  if (!home) return null;
  const above = index > 0 ? homeOf(homes[index - 1]) : undefined;
  return above?.machine === home.machine
    ? null
    : { id: home.machine, name: home.machineName, icon: machineIcon(home.machineOs) };
}

/** The key of the rows row `id` moves among: `local`, or its machine and workspace there; null for a row that doesn't
 * move (All Projects, or one of all of a machine workspace's projects, `whole`: their keys) */
export type MoveGroupOf = (id: string) => string | null;

/** The keys of the machine workspaces the workspace lists whole (`all`), whose rows don't move */
export function wholeSources(remote: readonly RemoteProject[]): Set<string> {
  return new Set(remote.filter((r) => r.all).map((r) => `${r.machine} ${r.workspace}`));
}

/** How rows are told apart for moving, by `homeOf` and the machine workspaces listed `whole` */
export function moveGroupOf(homeOf: HomeOf, whole: ReadonlySet<string>): MoveGroupOf {
  return (id) => {
    if (id === ALL_PROJECTS_ROW) return null;
    const home = homeOf(id);
    if (!home) return 'local';
    const key = `${home.machine} ${home.workspace}`;
    return whole.has(key) ? null : key;
  };
}

/** Where row `id` dropped at `at` among the rows `homes` (as shown, All Projects left out; `at` the place it lands
 * before, `homes.length` for the end) goes: before the row it then precedes in its group, or last of its group
 * (`null`); none when it doesn't move, or `at` is outside its group */
export function rowDrop(
  homes: readonly string[],
  id: string,
  at: number,
  groupOf: MoveGroupOf,
): { before: string | null } | null {
  const group = groupOf(id);
  const from = homes.indexOf(id);
  if (group === null || from < 0) return null;
  const members = homes.flatMap((h, i) => (groupOf(h) === group ? [i] : []));
  const [first, last] = [members[0], members[members.length - 1]];
  if (at < first || at > last + 1) return null;
  const landing = from < at ? at - 1 : at;
  if (landing === from) return null;
  const next = homes.filter((h) => h !== id)[landing];
  return { before: next !== undefined && groupOf(next) === group ? next : null };
}

/** Whether row `id` may be dropped at `at`: inside its own group */
export function dropsInGroup(homes: readonly string[], id: string, at: number, groupOf: MoveGroupOf): boolean {
  const group = groupOf(id);
  if (group === null || !homes.includes(id)) return false;
  const members = homes.flatMap((h, i) => (groupOf(h) === group ? [i] : []));
  return members.length > 0 && at >= members[0] && at <= members[members.length - 1] + 1;
}

/** Where row `id` moved one place up (−1) or down (1) goes within its group: before the row it then precedes, or last
 * (`null`); none at its group's edge, or for a row that doesn't move */
export function groupStep(
  homes: readonly string[],
  id: string,
  step: -1 | 1,
  groupOf: MoveGroupOf,
): { before: string | null } | null {
  const group = groupOf(id);
  if (group === null) return null;
  const members = homes.filter((h) => groupOf(h) === group);
  const at = members.indexOf(id);
  const to = at + step;
  if (at < 0 || to < 0 || to >= members.length) return null;
  return { before: members.filter((h) => h !== id)[to] ?? null };
}

/** A remote project's name under its machine's header: without the ` @ <machine>` the page adds to it */
export function withoutMachine(name: string, machineName: string): string {
  const suffix = ` @ ${machineName}`;
  return name.endsWith(suffix) ? name.slice(0, -suffix.length) : name;
}
