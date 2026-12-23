// The page for a project the address names that the workspace doesn't list (lib/routes.ts's `unknown` route): a
// project here, or one on another machine (`<id>@<machine>`, ATM-1040, docs/remote-projects-design.md §5.3), whose
// machine the app may not list at all. Only the app reaches other machines: the browser's page says to open it there.
import { REMOTE_PROJECT } from './address';

/** What the page says of a project it can't show */
export type UnknownProject =
  /** A project here the workspace doesn't list, or whose folder is gone */
  | { kind: 'here'; id: string }
  /** On another machine, named in the browser, which reaches none */
  | { kind: 'in-browser'; project: string; machine: string }
  /** On a machine the app doesn't list: it is added first */
  | { kind: 'no-machine'; project: string; machine: string }
  /** On a machine the app lists, though this workspace doesn't list the project */
  | { kind: 'not-listed'; project: string; machine: string; machineName: string };

/** The page for project `id`: `machines` the app lists (null while not known yet: none is said to be missing), and
 * whether the page is the app's */
export function unknownProject(
  id: string,
  machines: readonly { id: string; name?: string }[] | null,
  inApp: boolean,
): UnknownProject {
  const remote = REMOTE_PROJECT.exec(id);
  if (!remote) return { kind: 'here', id };
  const [, project, machine] = remote;
  if (!inApp) return { kind: 'in-browser', project, machine };
  const listed = machines?.find((m) => m.id === machine);
  if (machines && !listed) return { kind: 'no-machine', project, machine };
  return { kind: 'not-listed', project, machine, machineName: listed?.name ?? machine };
}
