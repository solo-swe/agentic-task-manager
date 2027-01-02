import {
  browserFetch,
  fetchFile,
  graphPageUrl,
  kanbanUrl,
  listUrl,
  progressPageUrl,
  projectsUrl,
  request,
  searchUrl,
  v1TasksUrl,
  WORKSPACES_URL,
  type Fetch,
  type Validators,
} from './api/http';
import { machineOsOf } from './api/remote';
import { DEFAULT_WORKSPACE } from './api/workspace';
import type {
  ArchiveHint,
  ArchiveMode,
  Board,
  GraphChanges,
  GraphPage,
  GraphRefresh,
  HeadingChanges,
  KanbanChanges,
  KanbanPage,
  KanbanRefresh,
  KindCounts,
  ListPage,
  MachineOs,
  ProgressChanges,
  ProgressPage,
  ProgressRefresh,
  ProjectHeading,
  ProjectStats,
  ProjectSummary,
  SearchResults,
  SprintViews,
  SyncStatus,
  TaskGraph,
  TaskHistory,
  TaskSnapshot,
  TaskTallies,
  WorkingCopy,
  WorkspaceProjects,
} from '$generated/api';
import { parseClaims, type Claim } from './claims';
import { collectionOf, EVERY_FEATURE, featuresOf, type Collection, type Feature } from './collections';
import type { Release } from './releases';
import { fromServedSprints, NO_SPRINTS, type SprintModel } from './sprints';
import type { Task, TasksFile } from './types';
import { DEFAULT_VOCABULARY, fromServed, type Vocabulary } from './vocab';

export { fetchProjectFile, projectFileUrl, type ProjectFile, type Validators } from './api/http';

export const DEFAULT_PROJECT_NAME = 'Task Dashboard';
/** The `default` workspace's projects (another workspace's: api/http.ts projectsUrl) */
export const PROJECTS_URL = '/api/projects';

export type { Board, BoardCard, ProjectSummary, SprintNumbers } from '$generated/api';

export type BoardColumnId = keyof Board;

/** Of a summary's tasks, those the page can open: one whose ID atm can't read is listed with none, and left out */
export function withIds<T extends { id: string | null }>(tasks: readonly T[]): (T & { id: string })[] {
  return tasks.filter((t): t is T & { id: string } => t.id !== null);
}

/** A registered project, as api/projects lists it */
export interface ProjectEntry {
  id: string;
  name: string;
  path: string;
  /** Its folder or tasks.json is gone */
  missing: boolean;
  summary: ProjectSummary | null;
  /** Its git worktrees, main first (empty outside git, or for a missing project) */
  worktrees?: WorkingCopy[];
  /** Where its logo is served (p/<id>/logo), or null without one; older servers don't send it */
  logo?: string | null;
}

/** What atm serves with a project's tasks: what a project's page loads, its tasks being its views' own pages
 * (ATM-1218) */
export interface LoadedProject {
  /** The collection they are of (ADR-019), and what its policy turns on */
  collection: Collection;
  features: Feature[];
  /** Whether the project's store keeps an archive (ATM-1216): a project on sidedb keeps none, and shows no archive */
  archive: ArchiveMode;
  projectName: string;
  meta: TasksFile['meta'];
  /** The file's size, in characters (≈ bytes: task files are mostly ASCII), for the archive notice (D-5.4) */
  bytes: number;
  /** What atm finds wrong with the task file as a whole, when it reads a malformed one as far as it can (T-377) */
  problems: string[];
  /** atm's suggestion to archive, when the task file is over meta.archive's thresholds (T-372); null otherwise */
  archiveHint: ArchiveHint | null;
  /** The project's vocabulary as atm resolved it (ATM-718) */
  vocab: Vocabulary;
  /** Its sprints and releases as atm counts them (ATM-720) */
  sprints: SprintModel;
  releases: Release[];
}

/** A project with all its tasks: what the views across projects read */
export interface LoadedTasks extends LoadedProject {
  tasks: Task[];
  taskMap: Map<string, Task>;
}

/** What atm serves beside the tasks, for parseTasksFile */
export interface TaskFileExtras {
  collection?: Collection;
  features?: Feature[];
  archive?: ArchiveMode;
  vocab?: Vocabulary;
  sprints?: SprintModel;
  releases?: Release[];
}

export function parseTasksFile(
  data: TasksFile,
  bytes = 0,
  problems: string[] = [],
  archiveHint: ArchiveHint | null = null,
  served: TaskFileExtras = {},
): LoadedTasks {
  const tasks = data.tasks ?? [];
  return {
    ...projectFacts(data.meta, bytes, problems, archiveHint, served),
    tasks,
    taskMap: new Map(tasks.map((t) => [t.id, t])),
  };
}

function projectFacts(
  meta: TasksFile['meta'],
  bytes: number,
  problems: string[],
  archiveHint: ArchiveHint | null,
  served: TaskFileExtras,
): LoadedProject {
  return {
    collection: served.collection ?? 'tasks',
    features: served.features ?? [...EVERY_FEATURE],
    archive: served.archive ?? 'kept',
    projectName: meta?.project || DEFAULT_PROJECT_NAME,
    meta,
    bytes,
    problems,
    archiveHint,
    vocab: served.vocab ?? DEFAULT_VOCABULARY,
    sprints: served.sprints ?? NO_SPRINTS,
    releases: served.releases ?? [],
  };
}

const isHint = (v: unknown): v is ArchiveHint =>
  !!v &&
  typeof v === 'object' &&
  typeof (v as ArchiveHint).bytes === 'number' &&
  typeof (v as ArchiveHint).archivable === 'number';

/** How many problems atm finds in the project's task file: the file's own, and its tasks' as atm's tally counts them
 * (T-377, ATM-1225); none of the tasks' before the tally comes */
export function problemCount(problems: readonly string[], tally: TaskTallies | null): number {
  return problems.length + (tally?.working.problems ?? 0);
}

const LOGO_URL = /^(?:p\/[^/?#:]+|api\/v2\/workspaces\/[^/?#:]+\/projects\/[^/?#:]+)\/logo$/;

const isProject = (p: unknown): p is ProjectEntry =>
  !!p && typeof p === 'object' && typeof (p as ProjectEntry).id === 'string' && !!(p as ProjectEntry).id;

/** A remote project the workspace lists (ATM-1043): on another machine, which only the app reaches; atm serve lists it
 * without its pages (docs/remote-projects-design.md §8) */
export interface RemoteProject {
  machine: string;
  /** The machine as the user calls it */
  machineName: string;
  /** The system it runs, as its connection last said (ATM-1092); none until it said */
  machineOs?: MachineOs;
  /** The machine's own workspace it is in */
  workspace: string;
  /** Every project of that workspace, rather than one */
  all: boolean;
  /** The project's ID and name there; null for all of a workspace's */
  id: string | null;
  name: string | null;
}

const text = (v: unknown): string | null => (typeof v === 'string' && v ? v : null);

/** The remote projects of a projects answer's `remote` list: an entry without a machine left out, anything else no
 * entry (an older server sends none) */
export function remoteFrom(list: unknown): RemoteProject[] {
  return (Array.isArray(list) ? list : []).flatMap((r: unknown) => {
    if (!r || typeof r !== 'object') return [];
    const e = r as Record<string, unknown>;
    const machine = text(e.machine);
    if (!machine) return [];
    const machineOs = machineOsOf(e.machine_os);
    return [
      {
        machine,
        machineName: text(e.machine_name) ?? machine,
        ...(machineOs ? { machineOs } : {}),
        workspace: text(e.workspace) ?? DEFAULT_WORKSPACE,
        all: e.all === true,
        id: text(e.id),
        name: text(e.name),
      },
    ];
  });
}

/** What a remote project's row says it is: its name there (else its ID), or all of its workspace's projects */
export function remoteLabel(remote: RemoteProject): string {
  if (remote.all) return `All projects of ${remote.workspace}`;
  return remote.name ?? remote.id ?? 'A project';
}

export type ProjectsResult =
  | { unchanged: true }
  | {
      unchanged: false;
      projects: ProjectEntry[];
      /** Its remote projects (ATM-1043) */
      remote: RemoteProject[];
      validators: Validators;
      /** The list as the answer gave it, before `projectsFrom`: what the app keeps for its next start (ATM-776) */
      listed: unknown;
      /** Its remote list as the answer gave it, before `remoteFrom`: kept with it (ATM-1039) */
      remoteListed: unknown;
    };

/**
 * Fetches api/projects, conditionally when `since` is given. Entries without an id are left out; a missing name falls
 * back to the id. Rejects with "HTTP <status>" for error responses and with the JSON error for invalid content.
 */
export async function loadProjects(fetchFn: Fetch = browserFetch, since?: Validators): Promise<ProjectsResult> {
  const file = await fetchFile(projectsUrl(), fetchFn, since);
  if (file.unchanged) return file;
  const data = file.data as Partial<Record<keyof WorkspaceProjects, unknown>> | null;
  const listed = data?.projects;
  return {
    unchanged: false,
    projects: projectsFrom(listed),
    remote: remoteFrom(data?.remote),
    validators: file.validators,
    listed,
    remoteListed: data?.remote,
  };
}

/** The projects of api/projects' list, as the page uses them: entries without an id left out, a missing name the id,
 * only the server's own logo route kept. Anything else is no project: an empty list */
export function projectsFrom(list: unknown): ProjectEntry[] {
  return (Array.isArray(list) ? list : []).filter(isProject).map((p) => ({
    id: p.id,
    name: typeof p.name === 'string' && p.name ? p.name : p.id,
    path: typeof p.path === 'string' ? p.path : '',
    missing: p.missing === true,
    summary: p.summary && typeof p.summary === 'object' ? p.summary : null,
    worktrees: Array.isArray(p.worktrees)
      ? p.worktrees
          .filter((w) => !!w && typeof w === 'object' && typeof w.path === 'string')
          .map((w) => ({ path: w.path, branch: typeof w.branch === 'string' ? w.branch : null, main: w.main === true }))
      : [],
    logo: typeof p.logo === 'string' && LOGO_URL.test(p.logo) ? `/${p.logo}` : null,
  }));
}

/** The `default` workspace's search (another workspace's: api/http.ts searchUrl) */
export const SEARCH_URL = '/api/search';

/**
 * The tasks matching `query` in every project of the workspace (api/search, T-258): their IDs per project id.
 * Anything unexpected in the answer is left out; a failed request throws.
 */
export async function searchProjects(query: string, fetchFn: Fetch = browserFetch): Promise<Map<string, Set<string>>> {
  const url = searchUrl();
  const res = await fetchFn(`${url}?q=${encodeURIComponent(query)}`, { cache: 'no-store' });
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  const data = (await res.json()) as Partial<SearchResults> | null;
  const found = new Map<string, Set<string>>();
  if (data && typeof data === 'object' && !Array.isArray(data))
    for (const [project, ids] of Object.entries(data))
      if (Array.isArray(ids)) found.set(project, new Set(ids.filter((id): id is string => typeof id === 'string')));
  return found;
}

/** A workspace, as api/v2/workspaces lists it */
export interface WorkspaceEntry {
  id: string;
  /** How many projects it lists */
  projects: number;
  /** How it looks, when set (ATM-839): the name it shows, one of the workspace icons (a Lucide name, ATM-885), one of
   * the project colors by name */
  name?: string;
  icon?: string;
  color?: string;
}

export interface Workspaces {
  workspaces: WorkspaceEntry[];
  /** The one opened last */
  recent: string;
}

/**
 * The workspaces and the one opened last (api/v2/workspaces, ADR-003 §5). A server without the route (an older one),
 * or any failure, is `default` alone: the dashboard then works as before workspaces.
 */
export async function loadWorkspaces(fetchFn: Fetch = browserFetch): Promise<Workspaces> {
  const alone: Workspaces = { workspaces: [{ id: DEFAULT_WORKSPACE, projects: 0 }], recent: DEFAULT_WORKSPACE };
  try {
    const resp = await fetchFn(WORKSPACES_URL, { cache: 'no-store' });
    if (!resp.ok) return alone;
    const data = (await resp.json()) as { workspaces?: unknown; recent?: unknown };
    const list = (Array.isArray(data.workspaces) ? data.workspaces : [])
      .filter((w): w is WorkspaceEntry => !!w && typeof w === 'object' && typeof w.id === 'string' && !!w.id)
      .map((w) => {
        const entry: WorkspaceEntry = { id: w.id, projects: typeof w.projects === 'number' ? w.projects : 0 };
        for (const field of ['name', 'icon', 'color'] as const) {
          const value: unknown = w[field];
          if (typeof value === 'string' && value) entry[field] = value;
        }
        return entry;
      });
    if (!list.some((w) => w.id === DEFAULT_WORKSPACE)) return alone;
    const recent =
      typeof data.recent === 'string' && list.some((w) => w.id === data.recent) ? data.recent : DEFAULT_WORKSPACE;
    return { workspaces: list, recent };
  } catch {
    return alone;
  }
}

export const WHOAMI_URL = '/__atm/whoami';

/**
 * The build of the dashboard the server holds now (its /__atm/whoami), or null when it doesn't say (a server or dev
 * server without it, or any failure): a new plugin version restarts the server with a new build.
 */
export async function serverBuild(fetchFn: Fetch = browserFetch): Promise<ServerBuild | null> {
  try {
    const resp = await fetchFn(WHOAMI_URL, { cache: 'no-store' });
    if (!resp.ok) return null;
    const info = (await resp.json()) as { build?: unknown; version?: unknown; api?: unknown; checkout?: unknown };
    if (typeof info.build !== 'string' || !info.build) return null;
    return {
      build: info.build,
      version: typeof info.version === 'string' && info.version ? info.version : null,
      api: typeof info.api === 'string' ? info.api : null,
      checkout: typeof info.checkout === 'string' && info.checkout ? info.checkout : null,
    };
  } catch {
    return null;
  }
}

/** The dashboard the server holds: its build, the atm version it is (ATM-891: the update bar names it), the change
 * API it speaks (ATM-1196), and the checkout of a build of a branch (ATM-1497), when it says */
export interface ServerBuild {
  build: string;
  version: string | null;
  api: string | null;
  checkout: string | null;
}

/**
 * A reload brings a new dashboard when the server holds another build than this page; unknown builds never do. The
 * build the user said "Not now" to (`dismissed`) isn't offered again; another one is.
 */
export function newBuildReady(pageBuild: string | undefined, server: string | null, dismissed?: string): boolean {
  return !!pageBuild && !!server && pageBuild !== server && server !== dismissed;
}

export type LoadResult = { unchanged: true } | { unchanged: false; loaded: LoadedTasks; validators: Validators };

type TaskViewList = Partial<Omit<TaskSnapshot, 'collection' | 'features' | 'archive' | 'problems' | 'archive_hint'>> & {
  collection?: unknown;
  features?: unknown;
  archive?: unknown;
  problems?: unknown;
  archive_hint?: unknown;
  sprints?: SprintViews;
  releases?: unknown;
};

/** Whether an answer says its project keeps an archive (ATM-1216): kept unless it says not, as an older atm's answer
 * names none */
export function archiveModeOf(value: unknown): ArchiveMode {
  return value === 'not_needed' ? 'not_needed' : 'kept';
}

function viewedTasks(list: TaskViewList): Task[] {
  return Array.isArray(list.tasks)
    ? list.tasks.map((view) => (view.derived ? { ...view.task, derived: view.derived } : view.task) as Task)
    : [];
}

function factsOf(list: TaskViewList): LoadedProject {
  const problems = Array.isArray(list.problems) ? list.problems.filter((p): p is string => typeof p === 'string') : [];
  return projectFacts(
    list.meta,
    typeof list.bytes === 'number' ? list.bytes : 0,
    problems,
    isHint(list.archive_hint) ? list.archive_hint : null,
    {
      collection: collectionOf(list.collection),
      features: featuresOf(list.features),
      archive: archiveModeOf(list.archive),
      vocab: fromServed(list.vocabulary),
      sprints: fromServedSprints(list.sprints),
      releases: Array.isArray(list.releases) ? list.releases : [],
    },
  );
}

/**
 * Fetches a project's tasks of `collection` (from the v1 route, with its meta: its tasks, or its inbox's items),
 * conditionally when `since` is given: a 304 means unchanged, and nothing is parsed. Rejects with "HTTP <status>" for
 * error responses and with the JSON error for invalid content.
 */
export async function loadTasks(
  project: string,
  fetchFn: Fetch = browserFetch,
  since?: Validators,
  collection: Collection = 'tasks',
): Promise<LoadResult> {
  const url = collection === 'tasks' ? v1TasksUrl(project) : `${v1TasksUrl(project)}?collection=${collection}`;
  const file = await fetchFile(url, fetchFn, since);
  if (file.unchanged) return file;
  const list = (file.data ?? {}) as TaskViewList;
  const tasks = viewedTasks(list);
  return {
    unchanged: false,
    loaded: { ...factsOf(list), tasks, taskMap: new Map(tasks.map((t) => [t.id, t])) },
    validators: file.validators,
  };
}

export type ProjectResult = { unchanged: true } | { unchanged: false; loaded: LoadedProject; validators: Validators };

/**
 * Fetches what atm serves with a project's tasks of `collection`, none of them (ATM-1218: the tasks route's page of
 * none, `limit=0`), conditionally when `since` is given, as `loadTasks`: what a project's page loads, its views asking
 * for their own pages.
 */
export async function loadProject(
  project: string,
  fetchFn: Fetch = browserFetch,
  since?: Validators,
  collection: Collection = 'tasks',
): Promise<ProjectResult> {
  const query = collection === 'tasks' ? 'limit=0' : `collection=${collection}&limit=0`;
  const file = await fetchFile(`${v1TasksUrl(project)}?${query}`, fetchFn, since);
  if (file.unchanged) return file;
  return { unchanged: false, loaded: factsOf((file.data ?? {}) as TaskViewList), validators: file.validators };
}

export type ArchiveResult = { unchanged: true } | { unchanged: false; tasks: Task[]; validators: Validators };

/**
 * Fetches a project's archived tasks (DM-5) from the v1 tasks route (`?archived=true`, T-372), conditionally when
 * `since` is given. A missing archive (404) is an empty one; an unreadable one is an error, like the tasks.
 */
export async function loadArchive(
  project: string,
  fetchFn: Fetch = browserFetch,
  since?: Validators,
): Promise<ArchiveResult> {
  const file = await fetchFile(`${v1TasksUrl(project)}?archived=true`, fetchFn, since, { tasks: [] });
  if (file.unchanged) return file;
  return { unchanged: false, tasks: viewedTasks((file.data ?? {}) as TaskViewList), validators: file.validators };
}

/** A tab's heading (ATM-1352) as the page takes it: what the project's load, its claims, tally, stats and sync gave
 * apart, and the facets of its filters; with where the store stood when it was read, which its refresh asks from
 * (ATM-1354) */
export interface HeadingLoad {
  cursor: string;
  loaded: LoadedProject;
  claims: Map<string, Claim>;
  tally: TaskTallies;
  facets: TaskTallies;
  stats: ProjectStats;
  sync: SyncStatus | null;
}

/** The Kanban tab's answer: its heading and each status column's first page */
export interface KanbanLoad extends HeadingLoad {
  columns: { statuses: string[]; page: TaskPageAnswer }[];
}

/** The Graph tab's answer: its heading and the graph */
export interface GraphLoad extends HeadingLoad {
  graph: TaskGraph;
}

/** The Progress tab's answer: its heading, its releases with their notes, and the history */
export interface ProgressLoad extends HeadingLoad {
  history: TaskHistory;
}

function headingLoad(cursor: string, heading: ProjectHeading): HeadingLoad {
  return {
    cursor,
    loaded: {
      ...factsOf(heading.facts),
      sprints: fromServedSprints(heading.sprints),
      releases: heading.releases.releases,
    },
    claims: parseClaims(heading.claims),
    tally: heading.tally,
    facets: heading.facets,
    stats: heading.stats,
    sync: heading.sync.sync ?? null,
  };
}

async function tabPage<T>(url: string, fetchFn: Fetch): Promise<T> {
  const answer = await request<T>(url, { cache: 'no-store' }, fetchFn);
  if (!answer.ok || answer.unchanged) throw new Error(answer.ok ? 'HTTP 304' : answer.message);
  return answer.body;
}

function since(query: URLSearchParams, last: HeadingLoad | undefined): URLSearchParams {
  if (!last?.cursor) return query;
  const asked = new URLSearchParams(query);
  asked.set('since', last.cursor);
  return asked;
}

function changesOf<P, C>(answer: P | ({ answer: 'changes' } & C)): C | null {
  return (answer as { answer?: string }).answer === 'changes' ? (answer as C) : null;
}

function withHeadingChanges<L extends HeadingLoad>(last: L, changes: { cursor: string; heading: HeadingChanges }): L {
  const { heading } = changes;
  const loaded =
    heading.sprints || heading.releases
      ? {
          ...last.loaded,
          ...(heading.sprints ? { sprints: fromServedSprints(heading.sprints) } : {}),
          ...(heading.releases ? { releases: heading.releases.releases } : {}),
        }
      : last.loaded;
  return {
    ...last,
    cursor: changes.cursor,
    loaded,
    claims: parseClaims(heading.claims),
    sync: heading.sync.sync ?? null,
    tally: heading.tally ?? last.tally,
    facets: heading.facets ?? last.facets,
    stats: heading.stats ?? last.stats,
  };
}

function withChangedNodes<N extends { id: string }>(
  nodes: readonly N[],
  fresh: readonly N[],
  changed: Set<string>,
): N[] {
  const byId = new Map(fresh.map((n) => [n.id, n]));
  const kept = nodes.flatMap((n) => {
    const now = byId.get(n.id);
    if (now) {
      byId.delete(n.id);
      return [now];
    }
    return changed.has(n.id) ? [] : [n];
  });
  return [...kept, ...byId.values()];
}

/** The Kanban tab as it was, `last`, with what changed since (ATM-1354): each column answered again in place of its
 * first page, the others keeping their cards but the changed tasks, which left them */
export function withKanbanChanges(last: KanbanLoad, changes: KanbanChanges): KanbanLoad {
  const load = withHeadingChanges(last, changes);
  if (!changes.columns.length) return load;
  const changed = new Set(changes.heading.changed);
  const before = new Map(last.columns.map((c) => [c.statuses.join('\n'), c.page.tasks]));
  return {
    ...load,
    columns: changes.columns.map((c) => ({
      statuses: c.statuses,
      page: {
        tasks: c.tasks
          ? viewedTasks({ tasks: c.tasks })
          : (before.get(c.statuses.join('\n')) ?? []).filter((t) => !changed.has(t.id)),
        total: c.total,
        kinds: c.kinds,
      },
    })),
  };
}

/** The Graph tab as it was, `last`, with what changed since (ATM-1354) */
export function withGraphChanges(last: GraphLoad, changes: GraphChanges): GraphLoad {
  const changed = new Set(changes.heading.changed);
  return {
    ...withHeadingChanges(last, changes),
    graph: {
      working: withChangedNodes(last.graph.working, changes.working, changed),
      archived: withChangedNodes(last.graph.archived, changes.archived, changed),
    },
  };
}

/** The Progress tab as it was, `last`, with what changed since (ATM-1354) */
export function withProgressChanges(last: ProgressLoad, changes: ProgressChanges): ProgressLoad {
  const changed = new Set(changes.heading.changed);
  return {
    ...withHeadingChanges(last, changes),
    history: {
      working: withChangedNodes(last.history.working, changes.working, changed),
      archived: withChangedNodes(last.history.archived, changes.archived, changed),
    },
  };
}

function kanbanLoad({ cursor, heading, columns }: KanbanPage): KanbanLoad {
  return {
    ...headingLoad(cursor, heading),
    columns: columns.map((c) => ({
      statuses: c.statuses,
      page: { tasks: viewedTasks({ tasks: c.tasks }), total: c.total, kinds: c.kinds },
    })),
  };
}

/** A project's Kanban tab in one request for the address's filters `query` (lib/tasks/list-query.ts `kanbanQuery`);
 * given the tab as it was, `last`, only what changed since, merged into it (ATM-1354). Rejects when it fails, an atm
 * without the route included */
export async function loadKanban(
  project: string,
  query: URLSearchParams,
  fetchFn: Fetch = browserFetch,
  last?: KanbanLoad,
): Promise<KanbanLoad> {
  const answer = await tabPage<KanbanPage | KanbanRefresh>(kanbanUrl(project, since(query, last)), fetchFn);
  const changes = changesOf<KanbanPage, KanbanChanges>(answer as KanbanPage);
  return last && changes ? withKanbanChanges(last, changes) : kanbanLoad(answer as KanbanPage);
}

/** A project's Graph tab in one request for the address's filters `query`; given the tab as it was, `last`, only what
 * changed since. Rejects when it fails, an atm without the route included */
export async function loadGraphPage(
  project: string,
  query: URLSearchParams,
  fetchFn: Fetch = browserFetch,
  last?: GraphLoad,
): Promise<GraphLoad> {
  const answer = await tabPage<GraphPage | GraphRefresh>(graphPageUrl(project, since(query, last)), fetchFn);
  const changes = changesOf<GraphPage, GraphChanges>(answer as GraphPage);
  if (last && changes) return withGraphChanges(last, changes);
  const { cursor, heading, graph } = answer as GraphPage;
  return { ...headingLoad(cursor, heading), graph };
}

/** A project's Progress tab in one request for the address's filters `query`; given the tab as it was, `last`, only
 * what changed since. Rejects when it fails, an atm without the route included */
export async function loadProgressPage(
  project: string,
  query: URLSearchParams,
  fetchFn: Fetch = browserFetch,
  last?: ProgressLoad,
): Promise<ProgressLoad> {
  const answer = await tabPage<ProgressPage | ProgressRefresh>(progressPageUrl(project, since(query, last)), fetchFn);
  const changes = changesOf<ProgressPage, ProgressChanges>(answer as ProgressPage);
  if (last && changes) return withProgressChanges(last, changes);
  const { cursor, heading, history } = answer as ProgressPage;
  return { ...headingLoad(cursor, heading), history };
}

/** The first pages of the List's groups `by` a grouping whose keys are `groups`, for its query `query`, in one
 * request, by their keys (the list route's groups, as its rows show them): rejects when it fails, an atm without the
 * route included */
export async function loadListGroups(
  project: string,
  query: URLSearchParams,
  by: string,
  groups: readonly string[],
  fetchFn: Fetch = browserFetch,
): Promise<Map<string, TaskPageAnswer>> {
  const answer = await request<ListPage>(listUrl(project, query, by, groups), { cache: 'no-store' }, fetchFn);
  if (!answer.ok || answer.unchanged) throw new Error(answer.ok ? 'HTTP 304' : answer.message);
  return new Map(
    answer.body.groups.map((g) => [g.key, { tasks: viewedTasks({ tasks: g.tasks }), total: g.total, kinds: g.kinds }]),
  );
}

/** A page of what a list query keeps (ATM-1235): its tasks, how many the query keeps in all, and those by kind */
export interface TaskPageAnswer {
  tasks: Task[];
  total: number;
  kinds: KindCounts;
}

const NO_KINDS: KindCounts = { todo: 0, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 };

/**
 * A page of a project's tasks the tasks route's `query` keeps (its filters, search, sort, offset and limit:
 * lib/tasks/list-query.ts), never cached, as the List asks again with each change. The archive of a project without
 * one (404, with `archived`) is empty; a refusal (400) or anything else that fails is an error with its words.
 */
export async function loadTaskPage(
  project: string,
  query: string,
  fetchFn: Fetch = browserFetch,
): Promise<TaskPageAnswer> {
  const answer = await request<TaskViewList>(`${v1TasksUrl(project)}?${query}`, { cache: 'no-store' }, fetchFn);
  if (answer.ok && !answer.unchanged) {
    const list = answer.body ?? {};
    return {
      tasks: viewedTasks(list),
      total: typeof list.total === 'number' ? list.total : 0,
      kinds: list.kinds ?? NO_KINDS,
    };
  }
  if (!answer.ok && answer.status === 404 && new URLSearchParams(query).get('archived') === 'true')
    return { tasks: [], total: 0, kinds: NO_KINDS };
  throw new Error(answer.ok ? 'HTTP 304' : answer.status ? 'HTTP ' + answer.status : answer.message);
}

/** What a search found (ATM-1214): the IDs of the tasks it keeps, or atm's words for a text that isn't a search */
export type SearchFound = { ids: Set<string> } | { refused: string };

/**
 * The tasks of a project's collection (its archive's, with `archived`) that `text` finds, as `atm task list --search`
 * finds them: from sidedb's index on a project on sidedb, by the same syntax in memory on files. A text that isn't a
 * search is atm's refusal (400) with its words; anything else that fails is an error.
 */
export async function findTasks(
  project: string,
  text: string,
  {
    collection = 'tasks',
    archived = false,
    limit,
  }: { collection?: Collection; archived?: boolean; limit?: number } = {},
  fetchFn: Fetch = browserFetch,
): Promise<SearchFound> {
  const query = new URLSearchParams({ search: text });
  if (collection !== 'tasks') query.set('collection', collection);
  if (archived) query.set('archived', 'true');
  if (limit !== undefined) query.set('limit', String(limit));
  const answer = await request<TaskViewList>(`${v1TasksUrl(project)}?${query}`, { cache: 'no-store' }, fetchFn);
  if (answer.ok && !answer.unchanged) return { ids: new Set(viewedTasks(answer.body ?? {}).map((t) => t.id)) };
  if (!answer.ok && answer.status === 400) return { refused: answer.message };
  if (archived && answer.status === 404) return { ids: new Set() };
  throw new Error(answer.ok ? 'HTTP 304' : answer.status ? 'HTTP ' + answer.status : answer.message);
}
