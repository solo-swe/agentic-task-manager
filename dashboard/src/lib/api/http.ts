import { isTauri } from '@tauri-apps/api/core';
import type { ReviewVersionAnswer } from '$generated/api';
import type { Collection } from '../collections';
import { dashboardVersion } from '../release-notes';
import { idSegment } from './id-segment';
import { ipcFetch } from './ipc';
import { remoteFetch, remoteRoute } from './remote';
import { apiWorkspace, workspacePrefix } from './workspace';

/** How the dashboard makes a request: the browser's fetch, or a test's */
export type Fetch = typeof fetch;

/** Whether the dashboard runs in the atm app (Tauri's window), picked once at start: its requests are then the app's
 * commands (api/ipc.ts), not HTTP */
export const inApp = typeof window !== 'undefined' && isTauri();

let changesHeld: string | null = null;

/** Hold the page's changes back, saying `reason`, or (null) send them again */
export function holdChanges(reason: string | null) {
  changesHeld = reason;
}

function isWrite(init?: RequestInit): boolean {
  const method = (init?.method ?? 'GET').toUpperCase();
  return method !== 'GET' && method !== 'HEAD';
}

function errorResponse(message: string, status: number): Response {
  return new Response(JSON.stringify({ error: message }), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

/** The transport: the browser's fetch to atm serve, a change held back while its atm speaks another change API; or in
 * the app the IPC one, a remote project's route sent to its machine (api/remote.ts, ATM-1039) */
export const browserFetch: Fetch = (input, init) => {
  if (!inApp) {
    if (changesHeld && isWrite(init)) return Promise.resolve(errorResponse(changesHeld, 426));
    return fetch(input, init);
  }
  const route = remoteRoute(urlOf(input));
  return route ? remoteFetch(route, init) : ipcFetch(input, init);
};

/** The web's transport, in the app too: a document's remote data (ATM-1101), from wherever CompMD's gate let it come,
 * never atm's own API, which goes through browserFetch */
export const webFetch: Fetch = (input, init) => fetch(input, init);

function urlOf(input: RequestInfo | URL): string {
  return typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
}

/** What atm serve computes for a project under p/<id>/ (the task files themselves come only through the v1 route) */
export type ProjectFile = 'claims.json' | 'worktrees.json';

export { idSegment };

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

/** How a project's syncing has gone, for the sync line (GET …/projects/<id>/sync, ATM-1215) */
export function syncUrl(project: string): string {
  return projectRoute(project, 'sync');
}

/** A project's tasks counted and the values its filters offer (GET …/projects/<id>/tally, ATM-1221): its inbox's with
 * `collection` inbox, as the tasks route's */
export function tallyUrl(project: string, collection: Collection = 'tasks'): string {
  const route = projectRoute(project, 'tally');
  return collection === 'tasks' ? route : `${route}?collection=${collection}`;
}

/** A project's Kanban tab in one answer for the address's filters `query` (GET …/projects/<id>/kanban, ATM-1352) */
export function kanbanUrl(project: string, query: URLSearchParams): string {
  return withQuery(projectRoute(project, 'kanban'), query);
}

/** A project's Graph tab in one answer for the address's filters `query` (GET …/projects/<id>/graph-page) */
export function graphPageUrl(project: string, query: URLSearchParams): string {
  return withQuery(projectRoute(project, 'graph-page'), query);
}

/** A project's Progress tab in one answer for the address's filters `query` (GET …/projects/<id>/progress-page) */
export function progressPageUrl(project: string, query: URLSearchParams): string {
  return withQuery(projectRoute(project, 'progress-page'), query);
}

function withQuery(route: string, query: URLSearchParams): string {
  const text = query.toString();
  return route + (text ? `?${text}` : '');
}

/** A project's List tab in one answer for the List's query `query`, the first pages of its groups `by` a grouping
 * whose keys are `groups` (GET …/projects/<id>/list) */
export function listUrl(project: string, query: URLSearchParams, by: string, groups: readonly string[]): string {
  const asked = new URLSearchParams(query);
  asked.set('by', by);
  for (const key of groups) asked.append('group', key);
  return `${projectRoute(project, 'list')}?${asked}`;
}

/** A project's tasks as the dependency graph draws them (GET …/projects/<id>/graph, ATM-1224) */
export function graphUrl(project: string): string {
  return projectRoute(project, 'graph');
}

/** A project's sprints with their figures (GET …/projects/<id>/sprints, ATM-1256) */
export function sprintsUrl(project: string): string {
  return projectRoute(project, 'sprints');
}

/** A project's releases with their figures and notes (GET …/projects/<id>/releases, ATM-1256) */
export function releasesUrl(project: string): string {
  return projectRoute(project, 'releases');
}

/** A project's agent work as the Agents tab draws it (GET …/projects/<id>/work, ATM-1231) */
export function workUrl(project: string): string {
  return projectRoute(project, 'work');
}

/** A project's tasks as the progress tab and the activity chart read them (GET …/projects/<id>/history, ATM-1232) */
export function historyUrl(project: string): string {
  return projectRoute(project, 'history');
}

/** A project's tasks' clashes for a person to settle (GET …/projects/<id>/clashes, ATM-1219) */
export function clashesUrl(project: string): string {
  return projectRoute(project, 'clashes');
}

/** One task of a project by any reference, with the tasks it links (GET …/projects/<id>/tasks/<key>, ATM-1222): its
 * inbox's with `collection` inbox, as the tasks route's */
export function taskUrl(project: string, key: string, collection: Collection = 'tasks'): string {
  const route = projectRoute(project, `tasks/${encodeURIComponent(key)}`);
  return collection === 'tasks' ? route : `${route}?collection=${collection}`;
}

/** One working task's revisions and what an undo and a redo of it would do (GET …/tasks/<key>/changes, ATM-1246) */
export function taskChangesUrl(project: string, key: string, collection: Collection = 'tasks'): string {
  const route = projectRoute(project, `tasks/${encodeURIComponent(key)}/changes`);
  return collection === 'tasks' ? route : `${route}?collection=${collection}`;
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

/** Files of a review's view with their patches, those its page's first answer left without one (`path` repeated, a
 * renamed file's old path beside it) */
export function reviewFilesUrl(
  project: string,
  review: string,
  round: number | null,
  against: number | null,
  paths: readonly string[],
): string {
  const params = new URLSearchParams();
  if (round) params.set('round', String(round));
  if (against) params.set('against', String(against));
  for (const path of paths) params.append('path', path);
  return `${projectRoute(project, 'reviews')}/${idSegment(review)}/files?${params}`;
}

/** An unsaved live view's page (ATM-628): `reviews/live`, `?base=` when one is chosen (else `HEAD`) */
export function unsavedLiveUrl(project: string, base: string | null): string {
  return `${projectRoute(project, 'reviews')}/live` + (base ? `?base=${encodeURIComponent(base)}` : '');
}

/** An image file of the project, its bytes, for an <img> (T-392); `at`: as that commit or tree has it (a review's
 * image file's side, ATM-689) */
export function v1FileUrl(project: string, path: string, at?: string): string {
  return (
    `${projectRoute(project, 'files')}?path=${encodeURIComponent(path)}` +
    (at ? `&at=${encodeURIComponent(at)}${keptFor()}` : '')
  );
}

/** What is behind a file's lines (ATM-1133, docs/multi-project-api.md §2.6a): `lines` in full (`<n>` or `<a>-<b>`),
 * as commit `at` has the file, else the working copy's. A v2 route only, `default`'s too */
export function annotationsUrl(project: string, path: string, at: string | null, lines: string): string {
  const query = new URLSearchParams({ path });
  if (at) query.set('at', at);
  query.set('lines', lines);
  const workspace = encodeURIComponent(apiWorkspace());
  return `/api/v2/workspaces/${workspace}/projects/${idSegment(project)}/annotations?${query}`;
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

/** What a request answered (ATM-745): its JSON body and its tags; unchanged since the version it asked about (a 304
 * to a conditional request); or why not: the server's `{"error": …}`, else "HTTP <status>", and status 0 when no
 * answer came (the request itself failed) */
export type Answer<T> =
  | { ok: true; unchanged: false; status: number; body: T; etag: string | null; lastModified: string | null }
  | { ok: true; unchanged: true; status: 304 }
  | { ok: false; status: number; message: string };

/** A request: its method (GET when none), its body (sent as JSON), its headers, the tag of the version already had
 * (sent as If-None-Match: a 304 is then `unchanged`), and the browser's cache mode (not used when none). In the app
 * every request is answered in full: `since` only matters over HTTP (D14, Hakan) */
export interface RequestOptions {
  method?: 'POST' | 'PATCH' | 'PUT' | 'DELETE';
  body?: unknown;
  headers?: Record<string, string>;
  since?: string;
  cache?: RequestCache;
}

/** What `resp` answered, as `Answer`: `conditional` when the request asked whether its version had changed. An error
 * answer's body is read for its `{"error": …}` if it has one; a success's must be JSON: one that isn't rejects, with
 * the parser's error */
export async function answerOf<T>(resp: Response, conditional = false): Promise<Answer<T>> {
  if (resp.status === 304 && conditional) return { ok: true, unchanged: true, status: 304 };
  if (!resp.ok) {
    const body: unknown = await resp.json().catch(() => null);
    const error = (body as { error?: unknown } | null)?.error;
    const message = typeof error === 'string' ? error : `HTTP ${resp.status}`;
    return { ok: false, status: resp.status, message: unreadableChange(resp.status, message) ?? message };
  }
  return {
    ok: true,
    unchanged: false,
    status: resp.status,
    body: (await resp.json()) as T,
    etag: resp.headers?.get('ETag') ?? null,
    lastModified: resp.headers?.get('Last-Modified') ?? null,
  };
}

/** What the page says of a change atm couldn't read (ATM-1196): with the change API's versions checked, that is a
 * bug, not something the user did, so it says so, the detail in the log; null for any other answer */
export const UNREADABLE_CHANGE = 'Something went wrong saving this change';
const UNREADABLE = [/^the body isn't JSON$/, /^not this request\b/];
function unreadableChange(status: number, message: string): string | null {
  if (status !== 400 || !UNREADABLE.some((words) => words.test(message))) return null;
  console.error('atm couldn’t read a change the page sent:', message);
  return UNREADABLE_CHANGE;
}

/** One request to atm's API through `fetchFn`, its answer as `Answer`: the one way the dashboard asks atm (ATM-745).
 * A request that fails (no answer) is status 0 with its message; a success that isn't JSON rejects (`answerOf`) */
export async function request<T>(
  url: string,
  options: RequestOptions = {},
  fetchFn: Fetch = browserFetch,
): Promise<Answer<T>> {
  const headers: Record<string, string> = {};
  if (options.body !== undefined) headers['Content-Type'] = 'application/json';
  Object.assign(headers, options.headers);
  if (options.since) headers['If-None-Match'] = options.since;
  const init: RequestInit = {};
  if (options.method) init.method = options.method;
  if (options.headers || Object.keys(headers).length) init.headers = headers;
  if (options.body !== undefined) init.body = JSON.stringify(options.body);
  if (options.cache) init.cache = options.cache;
  const conditional = 'If-None-Match' in headers || 'If-Modified-Since' in headers;
  let resp: Response;
  try {
    resp = await fetchFn(url, init);
  } catch (e) {
    return { ok: false, status: 0, message: (e as Error).message };
  }
  return answerOf<T>(resp, conditional);
}

/** Where the page changes something of a project's (its reviews, or its tasks, the inbox's items among them), in a
 * workspace */
export function projectChangeUrl(
  workspace: string,
  project: string,
  area: 'reviews' | 'tasks' | 'settlements',
  resource: string,
): string {
  return `/api/v2/workspaces/${encodeURIComponent(workspace)}/projects/${encodeURIComponent(project)}/${area}${resource}`;
}

/** A route of the workspaces': `resource` past `/api/v2/workspaces` (a workspace, its members, its projects) */
export function workspacesUrl(resource: string): string {
  return `${WORKSPACES_URL}${resource}`;
}

/** Where the page waits for a change to workspace `workspace` (its list) or, with `project`, to that project too
 * (ATM-1213) */
export function changesUrl(workspace: string, project: string | null): string {
  const url = `/api/v2/workspaces/${encodeURIComponent(workspace)}/changes`;
  return project ? `${url}?project=${encodeURIComponent(project)}` : url;
}

/** Wait until atm says workspace `workspace` or project `project` changed, or a while with no change went by (both are
 * answered the same: read again): true when it answered so, false when it refused (an unknown project, an older atm
 * without the route). Rejects when the request fails or `signal` ends it. */
export async function waitForChanges(
  workspace: string,
  project: string | null,
  signal: AbortSignal,
  fetchFn: Fetch = browserFetch,
): Promise<boolean> {
  const resp = await fetchFn(changesUrl(workspace, project), { signal, cache: 'no-store' });
  return resp.status === 204;
}

/** Where the page waits for review `review` of project `project` to be at a version other than `since` (ATM-1358) */
export function reviewChangesUrl(project: string, review: string, since: string): string {
  return `${projectRoute(project, `reviews/${encodeURIComponent(review)}/changes`)}?since=${encodeURIComponent(since)}`;
}

/** Wait until atm says review `review` is at a version other than `since`: that version, or null when a while went by
 * without one. Rejects when atm refuses, the request fails or `signal` ends it. */
export async function waitForReviewChange(
  project: string,
  review: string,
  since: string,
  signal: AbortSignal,
  fetchFn: Fetch = browserFetch,
): Promise<string | null> {
  const resp = await fetchFn(reviewChangesUrl(project, review, since), { signal, cache: 'no-store' });
  if (resp.status === 204) return null;
  if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
  return ((await resp.json()) as ReviewVersionAnswer).version;
}

/** Where the user's preferences for every project are kept (ATM-903) */
export const CUSTOMIZATION_URL = '/api/v1/customization';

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
  if (since?.lastModified) headers['If-Modified-Since'] = since.lastModified;
  const answer = await request<unknown>(url, { since: since?.etag, headers, cache: 'no-store' }, fetchFn);
  if (answer.ok && answer.unchanged) return { unchanged: true };
  if (!answer.ok) {
    if (answer.status === 404 && missing !== undefined) return { unchanged: false, data: missing, validators: {} };
    throw new Error(answer.status ? 'HTTP ' + answer.status : answer.message);
  }
  const validators: Validators = {};
  if (answer.etag) validators.etag = answer.etag;
  if (answer.lastModified) validators.lastModified = answer.lastModified;
  return { unchanged: false, data: answer.body, validators };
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
