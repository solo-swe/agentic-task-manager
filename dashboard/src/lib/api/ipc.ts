import { invoke } from '@tauri-apps/api/core';
import { DEFAULT_WORKSPACE } from './workspace';

interface AppError {
  kind: 'not_found' | 'invalid' | 'refused' | 'too_large' | 'conflict' | 'failed';
  message: string;
}

interface FileData {
  content_type: string;
  data: number[];
}

const STATUS: Record<AppError['kind'], number> = {
  not_found: 404,
  invalid: 400,
  refused: 403,
  too_large: 413,
  conflict: 409,
  failed: 500,
};

interface Call {
  command: string;
  args: Record<string, unknown>;
  image?: boolean;
}

function taskFilters(query: URLSearchParams): Record<string, unknown> {
  const flag = (name: string) => ['true', '1'].includes((query.get(name) ?? '').toLowerCase());
  const first = (name: string) => query.get(name) || undefined;
  const all = (name: string) => query.getAll(name).filter(Boolean);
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
    sort: first('sort'),
    offset: count('offset'),
    limit: count('limit'),
  };
}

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

function roundOf(query: URLSearchParams, name: string): number | undefined {
  const given = query.get(name);
  return given ? Number(given) : undefined;
}

function windowOf(query: URLSearchParams): { from?: string; to?: string } {
  return { from: query.get('from') || undefined, to: query.get('to') || undefined };
}

function projectCall(workspace: string, project: string, route: string[], query: URLSearchParams): Call | null {
  const at = { workspace, project };
  const [first, review, ...more] = route;
  if (first === 'reviews' && more.length === 0) {
    if (review === undefined) return { command: 'project_reviews', args: { ...at, filters: reviewFilters(query) } };
    if (review === '') return null;
    return {
      command: 'project_review',
      args: {
        ...at,
        review,
        round: roundOf(query, 'round'),
        against: roundOf(query, 'against'),
        base: query.get('base') || undefined,
      },
    };
  }
  if (first === 'reviews' && review && more.length === 1 && more[0] === 'files')
    return {
      command: 'project_review_files',
      args: {
        ...at,
        review,
        round: roundOf(query, 'round'),
        against: roundOf(query, 'against'),
        paths: query.getAll('path'),
      },
    };
  if (first === 'inbox' && review === 'asked' && more.length === 0) return { command: 'inbox_asked', args: at };
  if (first === 'tasks' && review && more.length === 0)
    return { command: 'project_task', args: { ...at, key: review, collection: query.get('collection') || null } };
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
      return { command: 'project_sync', args: at };
    case 'graph':
      return { command: 'project_graph', args: at };
    case 'sprints':
      return { command: 'project_sprints', args: at };
    case 'releases':
      return { command: 'project_releases', args: at };
    case 'work':
      return { command: 'project_work', args: at };
    case 'history':
      return { command: 'project_history', args: at };
    case 'clashes':
      return { command: 'project_clashes', args: at };
    case 'tally':
      return { command: 'project_tally', args: { ...at, filters: taskFilters(query) } };
    case 'list':
      return {
        command: 'project_list',
        args: { ...at, filters: taskFilters(query), by: query.get('by') ?? 'sprint', groups: query.getAll('group') },
      };
    case 'documents':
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
  const all = parsed.pathname.split('/').slice(1).map(decodeURIComponent);
  const [a, b, c, d, e, f, g] = parts;
  if (a === 'api' && b === 'v2' && c === 'workspaces') {
    if (d === undefined) return { command: 'list_workspaces', args: {} };
    if (e === 'projects' && f === undefined) return { command: 'list_projects', args: { workspace: d } };
    if (e === 'search' && f === undefined)
      return { command: 'search', args: { workspace: d, q: query.get('q') ?? '' } };
    if (e === 'timeline' && f === undefined) return { command: 'timeline', args: { workspace: d, ...windowOf(query) } };
    if (e === 'members' && f === undefined) return { command: 'workspace_members', args: { workspace: d } };
    if (e === 'projects' && f && g) return projectCall(d, f, all.slice(6), query);
    return null;
  }
  if (a === 'api' && b === 'projects' && c === undefined)
    return { command: 'list_projects', args: { workspace: DEFAULT_WORKSPACE } };
  if (a === 'api' && b === 'search' && c === undefined)
    return { command: 'search', args: { workspace: DEFAULT_WORKSPACE, q: query.get('q') ?? '' } };
  if (a === 'api' && b === 'timeline' && c === undefined)
    return { command: 'timeline', args: { workspace: DEFAULT_WORKSPACE, ...windowOf(query) } };
  if (a === 'api' && b === 'v1' && c === 'projects' && d && e)
    return projectCall(DEFAULT_WORKSPACE, d, all.slice(4), query);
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

const RELOADS = new Set(['list_projects', 'project_tasks', 'claims', 'worktrees']);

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
