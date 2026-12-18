// A project's right-click items for workspaces (ATM-845, docs/workspaces-sidebar-design.md §5.3 and §3): wherever a
// project is listed (New Tab's chooser, All projects' cards and chips, a project tab's row in the sidebar), *Add to
// workspace ▸* and *Move to workspace ▸* (the other workspaces, and *New workspace…*) and *Remove from <workspace>…*
// (the Workspaces screen's confirmation). A tab of a project the workspace shown doesn't list (a link followed from
// another workspace's project) offers *Add <project> to <workspace>* instead, from the workspace that lists it. A
// project on another machine offers *Copy path on <machine>* (ATM-1039) and *Remove from <workspace>…* (ATM-1107).
import type { MenuItem } from '../context-menus';
import type { WorkspaceEntry } from '../load';
import { workspaceName } from '../ui/WorkspaceMark.svelte';

/** What the items act through: the workspaces' changes and reads, the page (in tests, a fake recording each) */
export interface ProjectMenuDeps {
  /** The workspaces, in their order */
  workspaces(): readonly WorkspaceEntry[];
  /** The workspace shown */
  current(): string;
  /** The project's name, when the workspace shown lists it; none when it doesn't */
  listed(project: string): string | null;
  /** Project `project` of workspace `from` added to workspace `to` */
  add(to: string, from: string, project: string): Promise<{ ok: true } | { ok: false; message: string }>;
  /** Project `project` removed from workspace `from` (its tabs there closed) */
  remove(from: string, project: string): Promise<{ ok: true } | { ok: false; message: string }>;
  /** The workspace that lists project `project`, when another does (its ID there is the same) */
  findListing(project: string): Promise<string | null>;
  /** Go to `address` (a page of the Workspaces screen) */
  go(address: string): void;
  /** After a change: the workspaces and the projects read again */
  changed(): Promise<void>;
  /** A change refused: say why; `null`, made: nothing to say any more */
  refused(message: string | null): void;
  /** Where project `project` is, when it is on another machine (ATM-1039): the machine as the user calls it, and its
   * folder there */
  remote(project: string): { machineName: string; path: string } | null;
  /** `text` on the clipboard */
  copy(text: string): void;
}

/** The Workspaces screen's page: `screen` builds its addresses (address.ts `workspacesPage`) */
export type ScreenAt = (at: { selected?: string; draft?: boolean; removing?: string }) => string;

/** The items for project `project` */
export function projectWorkspaceItems(project: string, deps: ProjectMenuDeps, screen: ScreenAt): MenuItem[] {
  const here = deps.current();
  const workspaces = deps.workspaces();
  const hereName = workspaceName(workspaces.find((w) => w.id === here) ?? { id: here });
  const remove: MenuItem = {
    id: 'remove',
    label: `Remove from ${hereName}…`,
    separated: true,
    run: () => deps.go(screen({ selected: here, removing: project })),
  };
  // On another machine (docs/remote-projects-design.md §5.1): its folder there, to copy, as nothing here opens it; and
  // its removal from the workspace shown, confirmed on the Workspaces screen as a local project's (ATM-1107)
  const remote = deps.remote(project);
  if (remote)
    return remote.path
      ? [{ id: 'copy-path', label: `Copy path on ${remote.machineName}`, run: () => deps.copy(remote.path) }, remove]
      : [{ ...remove, separated: false }];
  const name = deps.listed(project);
  const run = (work: () => Promise<{ ok: true } | { ok: false; message: string }>) => () =>
    void work().then(async (result) => {
      deps.refused(result.ok ? null : result.message);
      await deps.changed();
    });

  // Not in the workspace shown: from the one that lists it
  if (name === null)
    return [
      {
        id: 'add-here',
        label: `Add ${project} to ${hereName}`,
        run: run(async () => {
          const from = await deps.findListing(project);
          if (!from) return { ok: false, message: `No workspace lists ${project}.` };
          return deps.add(here, from, project);
        }),
      },
    ];

  const others = workspaces.filter((w) => w.id !== here);
  const newWorkspace: MenuItem = {
    id: 'new-workspace',
    label: 'New workspace…',
    separated: others.length > 0,
    run: () => deps.go(screen({ draft: true })),
  };
  const to = (prefix: string, work: (w: WorkspaceEntry) => () => void): MenuItem[] => [
    ...others.map((w) => ({ id: `${prefix}-${w.id}`, label: workspaceName(w), run: work(w) })),
    { ...newWorkspace, id: `${prefix}-new` },
  ];
  return [
    {
      id: 'add-to',
      label: 'Add to workspace',
      run: () => {},
      items: to('add', (w) => run(() => deps.add(w.id, here, project))),
    },
    {
      id: 'move-to',
      label: 'Move to workspace',
      run: () => {},
      items: to('move', (w) =>
        run(async () => {
          const added = await deps.add(w.id, here, project);
          return added.ok ? deps.remove(here, project) : added;
        }),
      ),
    },
    remove,
  ];
}
