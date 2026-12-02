// The workspaces' changes from the Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §8): in the app its
// commands (ATM-840), in the browser the server's routes (ATM-841), from atm's own page with its session token, as
// JSON. Each acts as the user, only ever on the user's action. A folder is the app's alone (its picker, and setting up
// a project there); the webapp adds projects atm knows, by their ID.
import { invoke } from '@tauri-apps/api/core';
import { browserFetch, inApp } from './http';
import { token, type ChangeResult } from './review-changes';

/** How a workspace looks: each given is set, an empty one cleared */
export interface WorkspaceLook {
  name?: string;
  icon?: string;
  color?: string;
}

/** A project of a workspace's file, as its members list it */
export interface WorkspaceMember {
  id: string;
  name: string;
  path: string;
  missing: boolean;
}

/** `.` or `..` as an ID would send the write to another route (ATM-676, audit D7) */
const dotted = (...ids: string[]) => ids.some((id) => id === '.' || id === '..' || id === '');

/** One change: the app's command and its arguments, or the server's method, resource (past `/api/v2/workspaces`) and
 * body */
interface Change {
  command: string;
  args: Record<string, unknown>;
  method: 'POST' | 'PATCH' | 'DELETE';
  resource: string;
  body: unknown;
}

async function send(change: Change): Promise<ChangeResult> {
  if (inApp) {
    try {
      const body = await invoke<Record<string, unknown>>(change.command, change.args);
      return { ok: true, body };
    } catch (e) {
      return { ok: false, message: (e as { message?: string }).message ?? String(e) };
    }
  }
  const session = await token();
  if (!session) return { ok: false, message: 'This page wasn’t served by atm, so it can’t change the workspaces.' };
  try {
    const resp = await fetch(`/api/v2/workspaces${change.resource}`, {
      method: change.method,
      headers: { 'Content-Type': 'application/json', 'X-Atm-Session': session },
      body: JSON.stringify(change.body),
      cache: 'no-store',
    });
    const body = (await resp.json().catch(() => ({}))) as Record<string, unknown>;
    if (!resp.ok) return { ok: false, message: String(body.error ?? `HTTP ${resp.status}`) };
    return { ok: true, body };
  } catch (e) {
    return { ok: false, message: (e as Error).message };
  }
}

const at = (id: string) => `/${encodeURIComponent(id)}`;
const refused = (): ChangeResult => ({ ok: false, message: 'A workspace or project ID can’t be empty, . or ..' });

/** A workspace made, with its look */
export function createWorkspace(id: string, look: WorkspaceLook): Promise<ChangeResult> {
  if (dotted(id)) return Promise.resolve(refused());
  return send({
    command: 'create_workspace',
    args: { workspace: id, look },
    method: 'POST',
    resource: '',
    body: { id, ...look },
  });
}

/** A workspace's look, its place (before `before`, or the end with null), or both */
export function editWorkspace(
  id: string,
  edit: WorkspaceLook & { order?: { before: string | null } },
): Promise<ChangeResult> {
  if (dotted(id)) return Promise.resolve(refused());
  return send({
    command: 'edit_workspace',
    args: { workspace: id, edit },
    method: 'PATCH',
    resource: at(id),
    body: edit,
  });
}

/** A workspace deleted; its projects stay */
export function deleteWorkspace(id: string): Promise<ChangeResult> {
  if (dotted(id)) return Promise.resolve(refused());
  return send({ command: 'delete_workspace', args: { workspace: id }, method: 'DELETE', resource: at(id), body: {} });
}

/** A project atm knows, by its ID in workspace `from`, added to workspace `id` */
export function addKnownProject(id: string, from: string, project: string): Promise<ChangeResult> {
  if (dotted(id, from, project)) return Promise.resolve(refused());
  return send({
    command: 'add_workspace_project',
    args: { workspace: id, from: { kind: 'known', workspace: from, project } },
    method: 'POST',
    resource: `${at(id)}/projects`,
    body: { workspace: from, project },
  });
}

/** A project, by its ID, removed from workspace `id` only; its folder and tasks stay */
export function removeProject(id: string, project: string): Promise<ChangeResult> {
  if (dotted(id, project)) return Promise.resolve(refused());
  return send({
    command: 'remove_workspace_project',
    args: { workspace: id, project },
    method: 'DELETE',
    resource: `${at(id)}/projects${at(project)}`,
    body: {},
  });
}

/** The projects whose folder is gone, removed from workspace `id`: the app's only (the server has no route for it) */
export function pruneWorkspace(id: string): Promise<ChangeResult> {
  if (!inApp)
    return Promise.resolve({ ok: false, message: 'Removing missing projects is the app’s, or `atm workspace prune`.' });
  if (dotted(id)) return Promise.resolve(refused());
  return send({ command: 'prune_workspace', args: { workspace: id }, method: 'POST', resource: '', body: {} });
}

/** Workspace `id`'s members, as its file lists them (its ID, name, folder and whether it is missing); none when it
 * can't be read. Reading them doesn't open the workspace */
export async function loadMembers(id: string, fetchFn = browserFetch): Promise<WorkspaceMember[]> {
  if (dotted(id)) return [];
  try {
    const resp = await fetchFn(`/api/v2/workspaces${at(id)}/members`, { cache: 'no-store' });
    if (!resp.ok) return [];
    const data = (await resp.json()) as { members?: unknown };
    return (Array.isArray(data.members) ? data.members : [])
      .filter((m): m is Record<string, unknown> => !!m && typeof m === 'object' && typeof m.id === 'string')
      .map((m) => ({
        id: m.id as string,
        name: typeof m.name === 'string' && m.name ? m.name : (m.id as string),
        path: typeof m.path === 'string' ? m.path : '',
        missing: m.missing === true,
      }));
  } catch {
    return [];
  }
}
