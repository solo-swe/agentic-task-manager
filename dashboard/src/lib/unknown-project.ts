import { REMOTE_PROJECT } from './address';

/** What the page says of a project it can't show */
export type UnknownProject =
  | { kind: 'here'; id: string }
  | { kind: 'in-browser'; project: string; machine: string }
  | { kind: 'no-machine'; project: string; machine: string }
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
