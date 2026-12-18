// The Workspaces screen's rules (ATM-844, docs/workspaces-sidebar-design.md §5.1): what a new workspace is called and
// suggested to look like, where a dragged one goes, which projects can be added, and which tabs a removal closes.
import { workspaceOf } from './address';
import type { RemoteHome } from './api/remote';
import { tabProject, type AppTab } from './app-tabs.svelte';
import type { RemoteProject, WorkspaceEntry } from './load';
import { WORKSPACE_COLORS } from './project-colors';

/** The ID a new workspace named `name` gets: its letters and digits in lowercase, other runs a `-`, at most 64; empty
 * when nothing of the name is left (the name then needs letters or digits) */
export function workspaceId(name: string): string {
  return name
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9._]+/g, '-')
    .replace(/^[-.]+|-+$/g, '')
    .slice(0, 64)
    .replace(/-+$/, '');
}

/** Why `name` can't be a new workspace's, or null when it can: it is required, and unique among the workspaces (by
 * the ID it makes, or another's name) */
export function draftProblem(name: string, workspaces: readonly WorkspaceEntry[]): string | null {
  const trimmed = name.trim();
  if (!trimmed) return 'A workspace needs a name.';
  const id = workspaceId(trimmed);
  if (!id) return 'A name needs letters or digits.';
  const same = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: 'accent' }) === 0;
  if (workspaces.some((w) => w.id === id || same(w.name ?? w.id, trimmed)))
    return `There is a workspace called ${trimmed} already.`;
  return null;
}

/** The color a new workspace is suggested: the first no workspace has, else the first */
export function firstUnusedColor(workspaces: readonly WorkspaceEntry[]): string {
  const used = new Set(workspaces.map((w) => w.color));
  return WORKSPACE_COLORS.find((c) => !used.has(c)) ?? WORKSPACE_COLORS[0];
}

/** Where workspace `dragged` goes, dropped on `target` in `ids` (the user's order): before it, when it came from below;
 * after it (before the one after it, or at the end), when it came from above. None for a drop on itself */
export function dropOrder(ids: readonly string[], dragged: string, target: string): { before: string | null } | null {
  const from = ids.indexOf(dragged);
  const to = ids.indexOf(target);
  if (from < 0 || to < 0 || from === to) return null;
  if (from > to) return { before: target };
  return { before: ids[to + 1] ?? null };
}

/** A workspace one step up or down (the keyboard's way to reorder): where it goes; none at an end */
export function stepOrder(ids: readonly string[], id: string, step: 1 | -1): { before: string | null } | null {
  const at = ids.indexOf(id);
  const to = at + step;
  if (at < 0 || to < 0 || to >= ids.length) return null;
  return dropOrder(ids, id, ids[to]);
}

/** A project another workspace lists, which this one could add: its ID there, its name, and where it is listed */
export interface KnownProject {
  id: string;
  name: string;
  path: string;
  workspace: string;
}

/** The projects atm knows that workspace `here` doesn't list, each once (by its folder; the first workspace listing
 * it, in the user's order), by name; none that is missing */
export function knownElsewhere(
  members: ReadonlyMap<string, readonly { id: string; name: string; path: string; missing: boolean }[]>,
  order: readonly string[],
  here: string,
): KnownProject[] {
  const own = new Set((members.get(here) ?? []).map((m) => m.path));
  const seen = new Set<string>();
  const found: KnownProject[] = [];
  for (const w of order) {
    if (w === here) continue;
    for (const m of members.get(w) ?? []) {
      if (m.missing || own.has(m.path) || seen.has(m.path)) continue;
      seen.add(m.path);
      found.push({ id: m.id, name: m.name, path: m.path, workspace: w });
    }
  }
  return found.sort((a, b) => a.name.localeCompare(b.name));
}

/** A machine's entries in a workspace, as its Projects list shows them after its own (ATM-1053, remote projects design
 * §3.1): under the machine's name, each a project or all of one of the machine's workspaces */
export interface MachineEntries {
  machine: string;
  machineName: string;
  entries: MachineEntry[];
}

/** One remote entry's row: what it lists (its machine workspace, and the project's ID there or null for all of its) */
export interface MachineEntry {
  key: string;
  label: string;
  all: boolean;
  workspace: string;
  project: string | null;
}

/** What a remote entry's row says: its name there (else its ID), or `All projects of its default workspace` */
export function remoteEntryLabel(remote: RemoteProject): string {
  if (remote.all) return `All projects of its ${remote.workspace} workspace`;
  return remote.name ?? remote.id ?? 'A project';
}

/** A workspace's remote entries by machine, each machine where its first entry is, its entries in their order */
export function byMachine(remote: readonly RemoteProject[]): MachineEntries[] {
  const groups = new Map<string, MachineEntries>();
  for (const r of remote) {
    const group = groups.get(r.machine) ?? { machine: r.machine, machineName: r.machineName, entries: [] };
    group.entries.push({
      key: r.all ? `${r.workspace} *` : `${r.workspace} ${r.id ?? ''}`,
      label: remoteEntryLabel(r),
      all: r.all,
      workspace: r.workspace,
      project: r.all ? null : r.id,
    });
    groups.set(r.machine, group);
  }
  return [...groups.values()];
}

/** Whether `entry` lists project `project` of its machine workspace `workspace` */
const lists = (entry: MachineEntry, workspace: string, project: string) =>
  entry.workspace === workspace && (entry.all || entry.project === project);

/** The entry a removal of page project `home` asks for (ATM-1107: its right-click's *Remove from …*): its own, else
 * the entry of all of its machine workspace's that lists it; none when the workspace lists neither */
export function entryAsked(
  groups: readonly MachineEntries[],
  home: Pick<RemoteHome, 'machine' | 'workspace' | 'project'>,
): MachineEntry | null {
  const entries = groups.find((g) => g.machine === home.machine)?.entries ?? [];
  return (
    entries.find((e) => !e.all && lists(e, home.workspace, home.project)) ??
    entries.find((e) => e.all && e.workspace === home.workspace) ??
    null
  );
}

/** The window's tabs in `workspace` that removing remote entry `entry` of `group` closes (ATM-1107): those of the page
 * projects it lists (`homeOf` says where each tab's project is) that no other entry of the group still lists */
export function remoteClosingTabs(
  tabs: readonly AppTab[],
  workspace: string,
  group: MachineEntries,
  entry: MachineEntry,
  homeOf: (project: string) => RemoteHome | undefined,
): { open: AppTab[]; pinned: AppTab[] } {
  const affected = tabs.filter((t) => {
    const project = tabProject(t.address);
    const home = project ? homeOf(project) : undefined;
    if (workspaceOf(t.address) !== workspace || !home || home.machine !== group.machine) return false;
    if (!lists(entry, home.workspace, home.project)) return false;
    return !group.entries.some((other) => other !== entry && lists(other, home.workspace, home.project));
  });
  return { open: affected.filter((t) => !t.pinned), pinned: affected.filter((t) => t.pinned) };
}

/** The window's tabs in `workspace` (of `project` only, when given) that a removal closes: open ones at once, pinned
 * ones only once the user agrees */
export function closingTabs(
  tabs: readonly AppTab[],
  workspace: string,
  project?: string,
): { open: AppTab[]; pinned: AppTab[] } {
  const affected = tabs.filter(
    (t) => workspaceOf(t.address) === workspace && (project === undefined || tabProject(t.address) === project),
  );
  return { open: affected.filter((t) => !t.pinned), pinned: affected.filter((t) => t.pinned) };
}
