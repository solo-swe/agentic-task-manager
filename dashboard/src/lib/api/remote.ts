// Remote projects in the app (docs/remote-projects-design.md §5, docs/remote-access-design.md §5.3, ATM-1039): a
// project on another machine is a project of the page, under an ID of its own (`<id>@<machine>`, §5.3), and its
// requests are the ones a local project's are, sent to atm service there through the app's `remote_request` instead of
// answered here (api/ipc.ts turns them off to this module). Its routes there are the v2 ones of its own workspace
// there. While its machine isn't connected the page keeps what it showed and makes no change (§5.2): a write is refused
// before it leaves, and one in flight when the link drops says it may not have been made, as corridor never sends it
// again. A write is refused the same way while atm there speaks another change API than this app (ATM-1196).
import { invoke } from '@tauri-apps/api/core';
import type { MachineOs, RemoteReply } from '$generated/api';
import { apiFit, holdsChanges, machineChangesHeld, type ApiFit } from '../api-version';
import { idSegment } from './id-segment';

/** The systems atm names a machine's by (atm-common's `MachineOs`), as its connection last said: checked at runtime,
 * as another machine's atm may name one this page doesn't */
export const MACHINE_SYSTEMS: readonly MachineOs[] = ['linux', 'macos', 'windows'];

/** `value` as a machine's system; none for anything else */
export function machineOsOf(value: unknown): MachineOs | undefined {
  return MACHINE_SYSTEMS.find((os) => os === value);
}

/** Where a remote project is: its machine (by ID, and as the user calls it, and the system it runs when it said), and
 * its workspace and ID there */
export interface RemoteHome {
  machine: string;
  machineName: string;
  machineOs?: MachineOs;
  workspace: string;
  project: string;
}

/** A remote project's ID in the page: its ID there and its machine's, so two copies of one project stay apart */
export function remotePageId(project: string, machine: string): string {
  return `${project}@${machine}`;
}

/** The remote projects the page lists, by their page IDs: set with the workspace's list */
const homes = new Map<string, RemoteHome>();

/** The remote projects the page lists now, by page ID (the ones before are forgotten) */
export function setRemoteHomes(listed: Iterable<readonly [string, RemoteHome]>) {
  homes.clear();
  for (const [id, home] of listed) homes.set(id, home);
}

/** Where page project `id` is, when it is a remote one */
export function remoteHome(id: string): RemoteHome | undefined {
  return homes.get(id);
}

/** Whether each machine is connected now (its link's state), as the machines' notices say; one never told is taken as
 * connected, so the first request opens its link */
const connected = new Map<string, boolean>();

/** Machine `machine`'s connection is (`true`) or isn't connected now */
export function setMachineConnected(machine: string, now: boolean) {
  connected.set(machine, now);
}

/** How each machine's change API fits this app's (ATM-1196), from what its whoami said; one not asked yet is taken as
 * fitting, as before its first answer the page can't tell */
const apiFits = new Map<string, ApiFit>();

/** What atm on machine `machine` said its change API is: its `api`, or null for an atm that doesn't say it (one from
 * before versions, so older) */
export function setMachineApi(machine: string, api: string | null) {
  apiFits.set(machine, api === null ? 'server-older' : apiFit(api));
}

/** What a write lost in flight does once said: the page reloads (set by the page's state) */
let writeLost: (home: RemoteHome) => void = () => {};
export function onWriteLost(then: (home: RemoteHome) => void) {
  writeLost = then;
}

/** The words for a write refused while `machine` is away (§5.2: read-only until it is back) */
export function offlineWrite(machine: string): string {
  return `${machine} isn’t connected: nothing was changed. Try again once it is back.`;
}

/** The words for a write whose link dropped before its answer (§5.2) */
export function writeMayBeLost(machine: string): string {
  return `The connection to ${machine} dropped before it answered: the change may not have been made. The page reloads; check it before trying again.`;
}

/** A remote request: the project's home, and its route there from the server's root, its query included */
export interface RemoteRoute {
  home: RemoteHome;
  path: string;
}

/** What `p/<id>/<file>` is among a project's v2 routes */
const P_FILES: Record<string, string> = { 'claims.json': 'claims', 'worktrees.json': 'worktrees', logo: 'logo' };

/** Where a page URL goes when it is a remote project's route (`api/v1/projects/<id>/…`, another workspace's
 * `api/v2/workspaces/<w>/projects/<id>/…`, `p/<id>/<file>`): its home, and the route there; null for any other URL */
export function remoteRoute(url: string): RemoteRoute | null {
  const parsed = new URL(url, 'http://app.invalid');
  // Empty segments kept (`reviews/` names no review), past the leading slash
  const all = parsed.pathname.split('/').slice(1).map(decodeURIComponent);
  let id: string | undefined;
  let route: string[] = [];
  if (all[0] === 'api' && all[1] === 'v1' && all[2] === 'projects') [id, route] = [all[3], all.slice(4)];
  else if (all[0] === 'api' && all[1] === 'v2' && all[2] === 'workspaces' && all[4] === 'projects')
    [id, route] = [all[5], all.slice(6)];
  else if (all[0] === 'p' && all.length === 3 && P_FILES[all[2]]) [id, route] = [all[1], [P_FILES[all[2]]]];
  const home = id === undefined ? undefined : homes.get(id);
  if (!home || route.length === 0 || route[0] === '') return null;
  const there = `api/v2/workspaces/${idSegment(home.workspace)}/projects/${idSegment(home.project)}`;
  return { home, path: `${there}/${route.map(encodeURIComponent).join('/')}${parsed.search}` };
}

/** A JSON error as the page's `fetch` would get it from atm serve */
function errorAnswer(message: string, status: number): Response {
  return new Response(JSON.stringify({ error: message }), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

/** An app error's status (`AppError`'s kind), as atm serve answers it */
const STATUS: Record<string, number> = {
  not_found: 404,
  invalid: 400,
  refused: 403,
  too_large: 413,
  conflict: 409,
};

/** The request's body as bytes: a page sends JSON text, or none */
function bytesOf(body: RequestInit['body']): number[] {
  if (typeof body === 'string') return Array.from(new TextEncoder().encode(body));
  if (body instanceof Uint8Array) return Array.from(body);
  return [];
}

/** `fetch`'s shape for a remote project's route: sent to its machine, its answer as the page's `fetch` would get it */
export async function remoteFetch(route: RemoteRoute, init?: RequestInit): Promise<Response> {
  const { home, path } = route;
  const method = (init?.method ?? 'GET').toUpperCase();
  const writes = method !== 'GET' && method !== 'HEAD';
  if (writes && connected.get(home.machine) === false) return errorAnswer(offlineWrite(home.machineName), 503);
  const fit = apiFits.get(home.machine) ?? 'unknown';
  if (writes && holdsChanges(fit)) return errorAnswer(machineChangesHeld(home.machineName, fit), 426);
  const headers = [...new Headers(init?.headers).entries()];
  try {
    const answer = await invoke<RemoteReply>('remote_request', {
      machine: home.machine,
      request: { method, path, headers, body: bytesOf(init?.body) },
    });
    const empty = answer.status === 204 || answer.status === 304;
    return new Response(empty ? null : new Uint8Array(answer.body), {
      status: answer.status,
      headers: answer.headers,
    });
  } catch (e) {
    const error = (e ?? {}) as { kind?: string; message?: string };
    // A write that may have reached the machine: said so, and the page reloads before it is offered again
    if (writes && !(error.kind && error.kind in STATUS)) {
      writeLost(home);
      return errorAnswer(writeMayBeLost(home.machineName), 503);
    }
    return errorAnswer(error.message ?? String(e), (error.kind && STATUS[error.kind]) || 503);
  }
}

/** What machine `machine` answers to a GET of `path` (a route from its server's root, its query included), read as
 * JSON (ATM-1041: a workspace's search and timeline there); null when it can't be asked, answers anything but 2xx, or
 * not JSON */
export async function askMachine(machine: string, path: string): Promise<unknown> {
  try {
    const answer = await invoke<RemoteReply>('remote_request', {
      machine,
      request: { method: 'GET', path, headers: [], body: [] },
    });
    if (answer.status < 200 || answer.status >= 300) return null;
    return JSON.parse(new TextDecoder().decode(new Uint8Array(answer.body))) as unknown;
  } catch {
    return null;
  }
}

/** A machine's workspace's projects, as atm there lists them (`api/v2/workspaces/<w>/projects`), asked with the tag
 * the page last got: unchanged, its answer and tag, or why it can't be read now */
export type RemoteListing =
  | { ok: true; unchanged: true }
  | { ok: true; unchanged: false; projects: unknown; tag: string | null }
  | { ok: false; message: string };

/** Workspace `workspace`'s projects on machine `machine`, asked with `known` (the tag last got) */
export async function listRemoteProjects(machine: string, workspace: string, known?: string): Promise<RemoteListing> {
  try {
    const answer = await invoke<RemoteReply>('remote_request', {
      machine,
      request: {
        method: 'GET',
        path: `api/v2/workspaces/${idSegment(workspace)}/projects`,
        headers: known ? [['If-None-Match', known]] : [],
        body: [],
      },
    });
    if (answer.status === 304) return { ok: true, unchanged: true };
    if (answer.status < 200 || answer.status >= 300) return { ok: false, message: `HTTP ${answer.status}` };
    const tag = answer.headers.find(([name]) => name.toLowerCase() === 'etag')?.[1] ?? null;
    const text = new TextDecoder().decode(new Uint8Array(answer.body));
    const data = JSON.parse(text) as { projects?: unknown } | null;
    return { ok: true, unchanged: false, projects: data?.projects, tag };
  } catch (e) {
    const error = (e ?? {}) as { message?: string };
    return { ok: false, message: error.message ?? String(e) };
  }
}
