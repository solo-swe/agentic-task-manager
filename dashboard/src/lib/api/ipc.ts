// The dashboard's IPC transport (T-457): in the atm app, the same requests the browser makes of atm serve are the app's
// commands (app/src-tauri/src/commands.rs, ADR-003 §5), which answer what the REST routes do. `ipcFetch` takes the
// dashboard's own URLs (api/http.ts builds them: `default`'s v1 routes, another workspace's v2 ones) and answers each
// as a `Response` (a JSON one handing the command's answer through as it is, ATM-769), so everything above the client
// layer works unchanged. Its live changes come through the subscriptions' channels; the reloads they cause are
// conditional as in the browser (ATM-768): the reload commands (`RELOADS`) take the tag the page last got and answer
// none when it still matches, which is a `304` here.
import { invoke } from '@tauri-apps/api/core';
import { DEFAULT_WORKSPACE } from './workspace';

/** A command's error, as the app sends it (`AppError`) */
interface AppError {
  kind: 'not_found' | 'invalid' | 'refused' | 'too_large' | 'conflict' | 'failed';
  message: string;
}

/** An image the app sends (`FileData`) */
interface FileData {
  content_type: string;
  data: number[];
}

const STATUS: Record<AppError['kind'], number> = {
  not_found: 404,
  invalid: 400,
  refused: 403,
  too_large: 413,
  // Another holds it (ATM-664), as the server answers it
  conflict: 409,
  failed: 500,
};

/** A request the app can answer: the command, its arguments, and whether it answers with an image */
interface Call {
  command: string;
  args: Record<string, unknown>;
  image?: boolean;
}

/**
 * The filters of a tasks route's query, as the `project_tasks` and `project_tally` commands take them (`TaskFilters`):
 * each group's values repeated (ATM-1234)
 */
function taskFilters(query: URLSearchParams): Record<string, unknown> {
  const flag = (name: string) => ['true', '1'].includes((query.get(name) ?? '').toLowerCase());
  const first = (name: string) => query.get(name) || undefined;
  // A group's values, an empty one none
  const all = (name: string) => query.getAll(name).filter(Boolean);
  // A whole number as one; anything else as it came, for the app to refuse as the route does (ATM-1220)
  const count = (name: string) => {
    const given = first(name);
    return given !== undefined && /^\d+$/.test(given) ? Number(given) : given;
  };
  return {
    collection: first('collection') ?? 'tasks',
    sprint: query.getAll('sprint'),
    backlog: flag('backlog'),
    release: all('release'),
    component: all('component'),
    status: all('status'),
    type: all('type'),
    priority: all('priority'),
    stage: all('stage'),
    label: all('label'),
    agent: all('agent'),
    only: all('only'),
    ready: flag('ready'),
    blocked: flag('blocked'),
    in_pr: flag('in_pr'),
    with_user: flag('with_user'),
    question_for_you: flag('question_for_you'),
    archived: flag('archived'),
    search: first('search'),
    // The page (ATM-1220): its order, where it starts and how many it holds
    sort: first('sort'),
    offset: count('offset'),
    limit: count('limit'),
  };
}

/** The filters of a reviews route's query, as the `project_reviews` command takes them (`ReviewFilters`) */
function reviewFilters(query: URLSearchParams): Record<string, unknown> {
  const first = (name: string) => query.get(name) || undefined;
  return {
    q: query.get('q') ?? '',
    status: query.getAll('status').filter(Boolean),
    author: first('author'),
    reviewer: first('reviewer'),
    task: first('task'),
    branch: first('branch'),
  };
}

/** A round's number from a query, or undefined (the server's route refuses one that isn't; so does the command) */
function roundOf(query: URLSearchParams, name: string): number | undefined {
  const given = query.get(name);
  return given ? Number(given) : undefined;
}

/** A timeline's window, as its routes take it (ATM-816): `from` and `to`, none when not given */
function windowOf(query: URLSearchParams): { from?: string; to?: string } {
  return { from: query.get('from') || undefined, to: query.get('to') || undefined };
}

/** A project's route (`tasks`, `documents`, `reviews/<CR>`, …) as its command */
function projectCall(workspace: string, project: string, route: string[], query: URLSearchParams): Call | null {
  const at = { workspace, project };
  const [first, review, ...more] = route;
  if (first === 'reviews' && more.length === 0) {
    if (review === undefined) return { command: 'project_reviews', args: { ...at, filters: reviewFilters(query) } };
    if (review === '') return null;
    return {
      command: 'project_review',
      // `live`: an unsaved live view, against its `base` (ATM-628)
      args: {
        ...at,
        review,
        round: roundOf(query, 'round'),
        against: roundOf(query, 'against'),
        base: query.get('base') || undefined,
      },
    };
  }
  // Asked of you (ATM-814): the questions other projects' inboxes ask about what this one left there
  if (first === 'inbox' && review === 'asked' && more.length === 0) return { command: 'inbox_asked', args: at };
  // One task by any reference, with the tasks it links (ATM-1222)
  if (first === 'tasks' && review && more.length === 0)
    return { command: 'project_task', args: { ...at, key: review, collection: query.get('collection') || null } };
  // One task's revisions and what an undo and a redo of it would do (ATM-1246)
  if (first === 'tasks' && review && more.length === 1 && more[0] === 'changes') {
    const limit = query.get('limit');
    return {
      command: 'task_changes',
      args: { ...at, key: review, collection: query.get('collection') || null, limit: limit ? Number(limit) : null },
    };
  }
  if (route.length !== 1) return null;
  switch (first) {
    case 'tasks':
      return { command: 'project_tasks', args: { ...at, filters: taskFilters(query) } };
    case 'stats': {
      const ms = (name: string) => (query.get(name) ? Number(query.get(name)) : null);
      const tasks = query.get('tasks');
      return {
        command: 'project_stats',
        args: { ...at, tasks: tasks ? tasks.split(',').filter(Boolean) : null, from: ms('from'), to: ms('to') },
      };
    }
    case 'sync':
      // How its syncing has gone, for the sync line (ATM-1215)
      return { command: 'project_sync', args: at };
    case 'graph':
      // Its tasks as the dependency graph draws them (ATM-1224)
      return { command: 'project_graph', args: at };
    case 'sprints':
      // Its sprints with their figures (ATM-1256)
      return { command: 'project_sprints', args: at };
    case 'releases':
      // Its releases with their figures and notes (ATM-1256)
      return { command: 'project_releases', args: at };
    case 'work':
      // Its agent work as the Agents tab draws it (ATM-1231)
      return { command: 'project_work', args: at };
    case 'history':
      // Its tasks as the progress tab and the activity chart read them (ATM-1232)
      return { command: 'project_history', args: at };
    case 'clashes':
      // Its tasks' clashes for a person to settle (ATM-1219)
      return { command: 'project_clashes', args: at };
    case 'tally':
      // Its tasks counted, the values its filters offer (ATM-1221) and the facets of the query's filters (ATM-1234)
      return { command: 'project_tally', args: { ...at, filters: taskFilters(query) } };
    case 'documents':
      // No path (and no revision): the project's documents (ATM-765), as the route answers then
      if (!query.get('path') && !query.get('at'))
        return { command: 'project_documents', args: { ...at, q: query.get('q') || undefined } };
      return { command: 'document', args: { ...at, path: query.get('path') ?? '', at: query.get('at') || undefined } };
    case 'files':
      return {
        command: 'file',
        args: { ...at, path: query.get('path') ?? '', at: query.get('at') || undefined },
        image: true,
      };
    case 'annotations':
      // What is behind a file's lines (ATM-1133): those named in full, else each at a glance
      return {
        command: 'project_annotations',
        args: {
          ...at,
          path: query.get('path') ?? '',
          at: query.get('at') || undefined,
          lines: query.get('lines') || undefined,
        },
      };
    case 'timeline':
      // Its timeline (ATM-816): a window, and the bucket its zoom needs
      return {
        command: 'project_timeline',
        args: { ...at, ...windowOf(query), bucket: query.get('bucket') || undefined },
      };
    case 'claims':
    case 'claims.json':
      return { command: 'claims', args: at };
    case 'worktrees':
    case 'worktrees.json':
      return { command: 'worktrees', args: at };
    case 'logo':
      return { command: 'logo', args: at, image: true };
    default:
      return null;
  }
}

/** The command a dashboard URL is, or null for one the app doesn't answer (whoami: there is no server to restart) */
export function callFor(url: string): Call | null {
  const parsed = new URL(url, 'http://app.invalid');
  const parts = parsed.pathname.split('/').filter(Boolean).map(decodeURIComponent);
  const query = parsed.searchParams;
  // Empty segments matter here (`reviews/` names no review): keep them, past the leading slash
  const all = parsed.pathname.split('/').slice(1).map(decodeURIComponent);
  const [a, b, c, d, e, f, g] = parts;
  // The v2 routes: api/v2/workspaces[/<w>/projects | /<w>/search | /<w>/projects/<p>/<route…>]
  if (a === 'api' && b === 'v2' && c === 'workspaces') {
    if (d === undefined) return { command: 'list_workspaces', args: {} };
    if (e === 'projects' && f === undefined) return { command: 'list_projects', args: { workspace: d } };
    if (e === 'search' && f === undefined)
      return { command: 'search', args: { workspace: d, q: query.get('q') ?? '' } };
    if (e === 'timeline' && f === undefined) return { command: 'timeline', args: { workspace: d, ...windowOf(query) } };
    // A workspace's members, for the Workspaces screen (ATM-844)
    if (e === 'members' && f === undefined) return { command: 'workspace_members', args: { workspace: d } };
    if (e === 'projects' && f && g) return projectCall(d, f, all.slice(6), query);
    return null;
  }
  // The v1 routes: the default workspace's
  if (a === 'api' && b === 'projects' && c === undefined)
    return { command: 'list_projects', args: { workspace: DEFAULT_WORKSPACE } };
  if (a === 'api' && b === 'search' && c === undefined)
    return { command: 'search', args: { workspace: DEFAULT_WORKSPACE, q: query.get('q') ?? '' } };
  if (a === 'api' && b === 'timeline' && c === undefined)
    return { command: 'timeline', args: { workspace: DEFAULT_WORKSPACE, ...windowOf(query) } };
  if (a === 'api' && b === 'v1' && c === 'projects' && d && e)
    return projectCall(DEFAULT_WORKSPACE, d, all.slice(4), query);
  // p/<p>/…: its claims, worktrees and logo, as atm serve has them there
  if (a === 'p' && b && parts.length === 3 && ['claims.json', 'worktrees.json', 'logo'].includes(c))
    return projectCall(DEFAULT_WORKSPACE, b, [c], query);
  return null;
}

/**
 * A command's JSON answer as the `Response` the client reads (ATM-769): `json()` hands back `body` itself, as `invoke`
 * parsed it, never turned back into text to be parsed again (each answer was three copies, two in WebKit's own memory:
 * docs/memory-growth-analysis.md §3b). The client reads `ok`, `status`, `headers` and `json()`; `text()` is there for
 * anything else, made only when asked. Each `json()` gives the same object: the client never changes what it reads.
 */
export function answered(body: unknown, status = 200, tag?: string): Response {
  const headers = new Headers({ 'Content-Type': 'application/json' });
  if (tag) headers.set('ETag', tag);
  const answer = {
    ok: status >= 200 && status < 300,
    status,
    statusText: '',
    headers,
    redirected: false,
    type: 'basic',
    url: '',
    json: () => Promise.resolve(body),
    text: () => Promise.resolve(JSON.stringify(body)),
    clone: () => answered(body, status, tag),
  };
  return answer as unknown as Response;
}

const json = answered;

/** The commands a page reloads (ATM-768): each takes `known`, the tag the page last got, and answers `ReloadAnswer` */
const RELOADS = new Set(['list_projects', 'project_tasks', 'claims', 'worktrees']);

/** A reload command's answer (the app's `ReloadAnswer`): its tag, and its body, or null when the page's tag still
 * matches */
interface ReloadAnswer {
  tag: string;
  body: unknown;
}

/** `fetch`'s shape, answered by the app's commands, which only read: of a request's options, only a reload's
 * `If-None-Match` applies (ATM-768); every other request is answered in full, its options ignored (D14, Hakan on
 * ATM-745: a version asked about only matters over HTTP). The app's changes are its commands, never this */
export async function ipcFetch(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url;
  const call = callFor(url);
  if (!call) return json({ error: 'not found' }, 404);
  try {
    if (RELOADS.has(call.command)) {
      const known = new Headers(init?.headers).get('If-None-Match') ?? undefined;
      const { tag, body } = await invoke<ReloadAnswer>(call.command, { ...call.args, known });
      return body === null ? json(null, 304, tag) : json(body, 200, tag);
    }
    const answer = await invoke<unknown>(call.command, call.args);
    if (!call.image) return json(answer);
    if (answer === null) return json({ error: 'no logo' }, 404);
    const file = answer as FileData;
    return new Response(new Uint8Array(file.data), { status: 200, headers: { 'Content-Type': file.content_type } });
  } catch (e) {
    const error = e as Partial<AppError>;
    const status = (error.kind && STATUS[error.kind]) || 500;
    return json({ error: error.message ?? String(e) }, status);
  }
}
