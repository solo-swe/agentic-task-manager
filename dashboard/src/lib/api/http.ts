// The dashboard's client layer (docs/layered-architecture.md §1, §9 step 5): the only module that makes requests.
// Everything the dashboard reads comes from atm serve's REST API (docs/multi-project-api.md), through here; the rest
// of the dashboard takes a `Fetch` it can be given (tests pass their own) and never calls the network itself. An
// ESLint rule (eslint.config.js) keeps `fetch` out of every other module. URLs are from the server's root, since the
// page is served at several paths (/projects/<id>/…, T-429).

import { isTauri } from '@tauri-apps/api/core';
import { dashboardVersion } from '../release-notes';
import { idSegment } from './id-segment';
import { ipcFetch } from './ipc';
import { remoteFetch, remoteRoute } from './remote';
import { workspacePrefix } from './workspace';

/** How the dashboard makes a request: the browser's fetch, or a test's */
export type Fetch = typeof fetch;

/** Whether the dashboard runs in the atm app (Tauri's window), picked once at start: its requests are then the app's
 * commands (api/ipc.ts), not HTTP */
export const inApp = typeof window !== 'undefined' && isTauri();

/** The transport: the browser's fetch to atm serve, or in the app the IPC one, a remote project's route sent to its
 * machine (api/remote.ts, ATM-1039) */
export const browserFetch: Fetch = (input, init) => {
  if (!inApp) return fetch(input, init);
  const route = remoteRoute(urlOf(input));
  return route ? remoteFetch(route, init) : ipcFetch(input, init);
};

/** The web's transport, in the app too: a document's remote data (ATM-1101), from wherever CompMD's gate let it come,
 * never atm's own API, which goes through browserFetch */
export const webFetch: Fetch = (input, init) => fetch(input, init);

/** A request's URL, whatever `fetch` was given */
function urlOf(input: RequestInfo | URL): string {
  return typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
}

/** What atm serve computes for a project under p/<id>/ (the task files themselves come only through the v1 route) */
export type ProjectFile = 'claims.json' | 'worktrees.json';

export { idSegment };

/** A project's own route in the current workspace: `default`'s v1 one, or another workspace's v2 one */
function projectRoute(project: string, route: string): string {
  const prefix = workspacePrefix();
  const id = idSegment(project);
  return prefix ? `${prefix}/projects/${id}/${route}` : `/api/v1/projects/${id}/${route}`;
}

/** Where a project's file is served */
export function projectFileUrl(project: string, file: ProjectFile): string {
  const prefix = workspacePrefix();
  return prefix
    ? `${prefix}/projects/${idSegment(project)}/${file.replace(/\.json$/, '')}`
    : `/p/${idSegment(project)}/${file}`;
}

/** A project's tasks with what atm derives for them, and its meta (GET api/v1/projects/<id>/tasks, T-364) */
export function v1TasksUrl(project: string): string {
  return projectRoute(project, 'tasks');
}

/** A slice of a project's tasks and a period, as the stats route takes them (ATM-722): the IDs (none, the whole
 * project) and the period's start and end in ms */
export interface StatsRequest {
  tasks?: readonly string[];
  from?: number;
  to?: number;
}

/** A project's stats, progress and forecast for `request` (GET …/projects/<id>/stats, ATM-722) */
export function statsUrl(project: string, request: StatsRequest = {}): string {
  const query = new URLSearchParams();
  if (request.tasks) query.set('tasks', request.tasks.join(','));
  if (request.from !== undefined) query.set('from', String(Math.round(request.from)));
  if (request.to !== undefined) query.set('to', String(Math.round(request.to)));
  const text = query.toString();
  return projectRoute(project, 'stats') + (text ? `?${text}` : '');
}

/** Which of a project's inbox items a listing gives (docs/inbox-design.md §6, ATM-762) */
export type InboxState = 'created' | 'discarded' | 'injected' | 'all';

/** A project's inbox items (GET …/projects/<id>/inbox, ATM-761): those in `state` (the open ones by default), of the
 * archive with `archived` */
export function inboxUrl(project: string, state: InboxState = 'created', archived = false): string {
  const query = new URLSearchParams();
  if (state !== 'created') query.set('state', state);
  if (archived) query.set('archived', '1');
  const text = query.toString();
  return projectRoute(project, 'inbox') + (text ? `?${text}` : '');
}

/** *Asked of you* (GET …/projects/<id>/inbox/asked, ATM-814): the questions other projects' inboxes ask about what
 * this one left there */
export function askedUrl(project: string): string {
  return projectRoute(project, 'inbox/asked');
}

/** A project's timeline (GET …/projects/<id>/timeline, ATM-816) for a window (ISO times), task events summed per
 * `bucket` when given */
export function timelineUrl(project: string, from: string, to: string, bucket: string | null = null): string {
  const query = new URLSearchParams({ from, to });
  if (bucket) query.set('bucket', bucket);
  return `${projectRoute(project, 'timeline')}?${query}`;
}

/** All projects' timeline (GET <w>/timeline, api/timeline for `default`; ATM-816): each project's sprints and releases
 * in a window (ISO times) */
export function allTimelineUrl(from: string, to: string): string {
  const prefix = workspacePrefix();
  return `${prefix ? `${prefix}/timeline` : '/api/timeline'}?${new URLSearchParams({ from, to })}`;
}

/** A project's documents (GET …/projects/<id>/documents without a path, ATM-765): those `q` names, every one without */
export function documentsUrl(project: string, q = ''): string {
  const query = q.trim();
  return projectRoute(project, 'documents') + (query ? `?q=${encodeURIComponent(query)}` : '');
}

/** A file of the project for the document viewer: what it is, and the CompMD document to render (T-392) */
export function v1DocumentUrl(project: string, path: string): string {
  return `${projectRoute(project, 'documents')}?path=${encodeURIComponent(path)}`;
}

/** atm's version, the page's own (the same build serves both): what an answer the browser keeps for good is kept
 * under (ATM-672, audit H9), so a newer atm's isn't read from an older one's */
function keptFor(): string {
  const version = dashboardVersion();
  return version ? `&v=${encodeURIComponent(version)}` : '';
}

/** A file of the project as a commit or tree has it: a review round's side (ATM-574), kept per atm version */
export function v1DocumentAtUrl(project: string, path: string, revision: string): string {
  return `${v1DocumentUrl(project, path)}&at=${encodeURIComponent(revision)}${keptFor()}`;
}

/** What the reviews page lists by (docs/multi-project-api.md §2.9): each one given must fit */
export interface ReviewQuery {
  q?: string;
  status?: string[];
  author?: string;
  reviewer?: string;
  task?: string;
  branch?: string;
}

/** A project's reviews the query keeps, the latest activity first (ATM-574) */
export function reviewsUrl(project: string, query: ReviewQuery = {}): string {
  const params = new URLSearchParams();
  if (query.q) params.set('q', query.q);
  for (const status of query.status ?? []) params.append('status', status);
  for (const key of ['author', 'reviewer', 'task', 'branch'] as const) {
    const value = query[key];
    if (value) params.set(key, value);
  }
  const search = params.toString();
  return projectRoute(project, 'reviews') + (search ? `?${search}` : '');
}

/** A review's page for one view: round `round` (the latest when none), against round `against` (ATM-574) */
export function reviewUrl(project: string, review: string, round?: number | null, against?: number | null): string {
  const params = new URLSearchParams();
  if (round) params.set('round', String(round));
  if (against) params.set('against', String(against));
  const search = params.toString();
  return `${projectRoute(project, 'reviews')}/${idSegment(review)}` + (search ? `?${search}` : '');
}

/** An image file of the project, its bytes, for an <img> (T-392); `at`: as that commit or tree has it (a review's
 * image file's side, ATM-689) */
export function v1FileUrl(project: string, path: string, at?: string): string {
  return (
    `${projectRoute(project, 'files')}?path=${encodeURIComponent(path)}` +
    (at ? `&at=${encodeURIComponent(at)}${keptFor()}` : '')
  );
}

/** The current workspace's projects, with their summaries (api/projects for `default`) */
export function projectsUrl(): string {
  const prefix = workspacePrefix();
  return prefix ? `${prefix}/projects` : '/api/projects';
}

/** Search across the current workspace's projects (api/search for `default`) */
export function searchUrl(): string {
  const prefix = workspacePrefix();
  return prefix ? `${prefix}/search` : '/api/search';
}

/** The workspaces, and the one opened last (docs/multi-project-api.md §2.8) */
export const WORKSPACES_URL = '/api/v2/workspaces';

/** What the server said identifies this version of a file, sent back to ask "has it changed?" */
export interface Validators {
  etag?: string;
  lastModified?: string;
}

/** A file's answer: unchanged, or its JSON parsed (`data`), as the response gives it: in the app the command's answer
 * itself, never turned back into text (ATM-769) */
export type FileResult = { unchanged: true } | { unchanged: false; data: unknown; validators: Validators };

/**
 * Fetches a URL from the server (D-5.1). With the validators of the last load, the request is conditional
 * (If-None-Match / If-Modified-Since): a 304 means unchanged. The browser's cache is bypassed so the 304 reaches us
 * instead of a cached copy; atm serve and the Vite dev server both answer it. `missing` is returned for a 404 when
 * given; other error responses reject with "HTTP <status>".
 */
export async function fetchFile(
  url: string,
  fetchFn: Fetch,
  since?: Validators,
  missing?: unknown,
): Promise<FileResult> {
  const headers: Record<string, string> = {};
  if (since?.etag) headers['If-None-Match'] = since.etag;
  if (since?.lastModified) headers['If-Modified-Since'] = since.lastModified;
  const resp = await fetchFn(url, { cache: 'no-store', headers });
  if (resp.status === 304 && since) return { unchanged: true };
  if (resp.status === 404 && missing !== undefined) return { unchanged: false, data: missing, validators: {} };
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  const validators: Validators = {};
  const etag = resp.headers.get('ETag');
  const lastModified = resp.headers.get('Last-Modified');
  if (etag) validators.etag = etag;
  if (lastModified) validators.lastModified = lastModified;
  return { unchanged: false, data: await resp.json(), validators };
}

/** fetchFile for a project's file (p/<id>/<file>) */
export function fetchProjectFile(
  project: string,
  file: ProjectFile,
  fetchFn: Fetch,
  since?: Validators,
  missing?: unknown,
): Promise<FileResult> {
  return fetchFile(projectFileUrl(project, file), fetchFn, since, missing);
}
