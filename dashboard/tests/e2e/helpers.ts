import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test as base, expect, type Page, type Route } from '@playwright/test';
import { API_VERSION, type CommitLocation, type FieldClash, type SyncStatus } from '../../../.generated/dashboard/api';
import { compmdVersion } from '../../build/compmd';
import type { KeptTabs } from '../../src/lib/api/shell';
import type { FilterGroup } from '../../src/lib/filters';
import { PREFS_KEY } from '../../src/lib/prefs';
import type { ViewId } from '../../src/lib/tabs';

export { expect };

export type TasksData = { meta?: Record<string, unknown>; tasks: Record<string, unknown>[] };

// atm serve's API (docs/multi-project-api.md): the project list, and each project's files under p/<id>/
const PROJECTS_JSON = /\/api\/projects(\?.*)?$/;
const TASKS_JSON = /\/p\/([^/]+)\/tasks\.json(\?.*)?$/;
const CLAIMS_JSON = /\/p\/([^/]+)\/claims\.json(\?.*)?$/;
const ARCHIVE_JSON = /\/p\/([^/]+)\/tasks-archive\.json(\?.*)?$/;
const WORKTREES_JSON = /\/p\/([^/]+)\/worktrees\.json(\?.*)?$/;
const LOGO = /\/p\/([^/]+)\/logo(\?.*)?$/;
const SEARCH = /\/api\/search(\?.*)?$/;
const WORKSPACES = /\/api\/v2\/workspaces(\?.*)?$/;
/** Two of atm's skills, for the app's agent commands (asApp) */
const AGENT_SKILLS = ['atm-do-task', 'atm-serve'];
const WORKSPACE_PROJECTS = /\/api\/v2\/workspaces\/[^/]+\/projects(\?.*)?$/;
/** A workspace's members (ATM-844) */
const WORKSPACE_MEMBERS = /\/api\/v2\/workspaces\/([^/?]+)\/members(\?.*)?$/;
/** The page's wait for a change to a workspace or project (ATM-1213) */
const WAIT_FOR_CHANGES = /\/api\/v2\/workspaces\/([^/?]+)\/changes(\?.*)?$/;
/** The workspaces' changes (ATM-841): the list, a workspace, its projects, one of them */
const WORKSPACE_CHANGES = /\/api\/v2\/workspaces(?:\/([^/?]+)(?:\/projects(?:\/([^/?]+))?)?)?(\?.*)?$/;
const V1_TASKS = /\/api\/v1\/projects\/([^/]+)\/tasks(\?.*)?$/;
const V1_STATS = /\/api\/v1\/projects\/([^/]+)\/stats(\?.*)?$/;
const V1_SYNC = /\/api\/v1\/projects\/([^/]+)\/sync$/;
const V1_TALLY = /\/api\/v1\/projects\/([^/]+)\/tally(\?.*)?$/;
const V1_TASK = /\/api\/v1\/projects\/([^/]+)\/tasks\/([^/?]+)(\?.*)?$/;
/** One task's revisions and its undo list (ATM-1246) */
const V1_TASK_CHANGES = /\/api\/v1\/projects\/([^/]+)\/tasks\/([^/?]+)\/changes(\?.*)?$/;
/** A task's last change undone or made again (ATM-1246) */
const TASK_UNDO = /\/api\/v2\/workspaces\/[^/]+\/projects\/([^/]+)\/tasks\/([^/?]+)\/(undo|redo)(?:\?.*)?$/;
const V1_GRAPH = /\/api\/v1\/projects\/([^/]+)\/graph$/;
const V1_PLAN = /\/api\/v1\/projects\/([^/]+)\/(sprints|releases)$/;
const V1_WORK = /\/api\/v1\/projects\/([^/]+)\/work$/;
const V1_CLASHES = /\/api\/v1\/projects\/([^/]+)\/clashes$/;
const V1_HISTORY = /\/api\/v1\/projects\/([^/]+)\/history$/;
const SETTLEMENTS = /\/api\/v2\/workspaces\/[^/]+\/projects\/[^/]+\/settlements$/;
/** A project's timeline (ATM-816) */
const V1_TIMELINE = /\/api\/v1\/projects\/([^/]+)\/timeline(\?.*)?$/;
/** All projects' timeline (ATM-816, the default workspace's) */
const ALL_TIMELINE = /\/api\/timeline(\?.*)?$/;
/** A project's documents route: a file (`?path=`), or without a path its documents' listing (ATM-766) */
const V1_DOCUMENTS = /\/api\/v1\/projects\/([^/]+)\/documents(\?|$)/;
const V1_FILES = /\/api\/v1\/projects\/([^/]+)\/files\?/;
/** A project's reviews, or one review's page (ATM-574) */
const V1_REVIEWS = /\/api\/v1\/projects\/([^/]+)\/reviews(?:\/([^/?]+))?(?:\?.*)?$/;
/** The review routes that change something, always v2 (ATM-572): the project, and the path past `reviews` */
const V2_REVIEW_CHANGES = /\/api\/v2\/workspaces\/[^/]+\/projects\/([^/]+)\/reviews(\/[^?]*)?(?:\?.*)?$/;
/** What is behind a file's lines (ATM-1133), a v2 route only */
const V2_ANNOTATIONS = /\/api\/v2\/workspaces\/[^/]+\/projects\/([^/]+)\/annotations(?:\?.*)?$/;
/** A task of a project, v2's, where the page's PATCH edits it (ATM-1171) */
const TASK_EDIT = /\/api\/v2\/workspaces\/[^/]+\/projects\/([^/]+)\/tasks\/([^/?]+)(?:\?.*)?$/;
/** A project's tasks, where the page's POST adds an inbox item, and a task's status, where its PUT moves one
 * (ATM-1182), v2's */
const TASK_CHANGE = /\/api\/v2\/workspaces\/[^/]+\/projects\/([^/]+)\/tasks(?:\/([^/?]+)\/status)?(?:\?.*)?$/;
/** A project's *Asked of you* (ATM-814), v1's and v2's */
const INBOX_ASKED = /\/api\/(?:v1\/projects|v2\/workspaces\/[^/]+\/projects)\/([^/]+)\/inbox\/asked(?:\?.*)?$/;

/** The Settings page, from the ⋯ menu's Settings… (ATM-964) */
export async function openSettings(page: Page) {
  await openMenu(page, '#settings-btn');
  await page.locator('#settings-open').click();
  await expect(page.locator('#settings-page')).toBeVisible();
}

/** Back from the Settings page to the page it was opened from (one step: its sections replace each other) */
export async function leaveSettings(page: Page) {
  await page.goBack();
  await expect(page.locator('#settings-page')).toHaveCount(0);
}

/** The Settings page on `section` (look, documents, tabs, features, general, about), from the ⋯ menu */
export async function openSettingsSection(page: Page, section: string) {
  await openSettings(page);
  await page.locator(`#settings-item-${section}`).click();
  await expect(page.locator(`#settings-${section}`)).toBeVisible();
}

/** Settings ▸ Header and tabs, where the views' tabs and the pills are chosen (ATM-903, ATM-964); the cards' chips
 * are Look's */
export async function openCustomization(page: Page) {
  await openSettingsSection(page, 'tabs');
}

/** The workspaces the specs use, their tabs already turned into Projects rows (ATM-961) */
const UPGRADED_WORKSPACES = ['default', 'work', 'side-projects', 'lab'];

/** The user's customization (ATM-903), read and replaced whole */
const CUSTOMIZATION = /\/api\/v1\/customization(\?.*)?$/;
/** The page's copy of it (customization.svelte.ts CUSTOMIZATION_COPY_KEY) */
const CUSTOMIZATION_COPY_KEY = 'atm-dashboard:customization';

const viewOf = (tabs: string[], shown: string[] = tabs) => tabs.map((tab) => ({ tab, shown: shown.includes(tab) }));
const PROJECT_TABS = [
  'kanban',
  'list',
  'graph',
  'project',
  'inbox',
  'reviews',
  'documents',
  'timeline',
  'progress',
  'agents',
];
const ALL_TABS = ['projects', 'board', 'list', 'reviews', 'timeline', 'progress', 'agents'];

/** The cards' chips (ATM-905), in `order`, those in `shown` shown, each as text */
const chipsOf = (order: string[], shown = order) =>
  order.map((chip) => ({ chip, shown: shown.includes(chip), look: 'text' }));

/** Every tab of every view, the timeline strip, every chip on the cards as they were, and the pills as buttons: the dashboard as it was
 * before customization, which the specs written before it expect */
export const EVERYTHING = {
  project_view: viewOf(PROJECT_TABS),
  all_projects_view: viewOf(ALL_TABS),
  timeline_strip: true,
  card_chips: chipsOf(['kind', 'priority', 'components', 'labels']),
  pills: 'advanced',
};

/** The features (lib/customization.ts FEATURES, ATM-964), in their order: not imported, as that module needs Vite */
const FEATURES = [
  'sprints',
  'releases',
  'components',
  'reviews',
  'live_reviews',
  'inbox',
  'timeline',
  'analysis',
  'progress',
  'forecasts',
  'activity',
  'workspaces',
  'frozen_tabs',
];

/** Every feature on, as atm keeps them; a customization kept without any reads as this */
export const ALL_FEATURES = FEATURES.map((feature) => ({ feature, on: true }));

/** A new user's: Kanban only, Overview only, no strip, the priority only on cards, the pills basic */
export const DEFAULTS = {
  project_view: viewOf(PROJECT_TABS, ['kanban']),
  all_projects_view: viewOf(ALL_TABS, ['projects']),
  timeline_strip: false,
  card_chips: chipsOf(['priority', 'kind', 'labels', 'components'], ['priority']),
  pills: 'basic',
};

/** An inbox item, as atm keeps it */
export interface FixtureInboxItem {
  id: string;
  text: string;
  state: 'created' | 'discarded' | 'injected';
  reason?: string;
  tasks?: string[];
  created_at?: string;
  created_by?: string;
  from_project?: string;
  /** Its thread (ATM-812), and what atm works out of it on each answer */
  replies?: { id: string; kind: string; body: string; by?: string; answers?: string; open?: boolean }[];
  open_questions?: string[];
  waiting_on_requester?: boolean;
}

/** A file as the documents route answers it (docs/multi-project-api.md §2.6): Markdown by default, as it is */
export function projectDocument(path: string, text: string, fields: Record<string, unknown> = {}) {
  return {
    path,
    kind: 'markdown',
    language: null,
    text,
    document: text,
    line_offset: 0,
    lines: text.split('\n').length - (text.endsWith('\n') ? 1 : 0),
    bytes: text.length,
    modified_at: '2026-01-01T00:00:00Z',
    tracked: true,
    commit: 'c0ffee'.padEnd(40, '0'),
    ...fields,
  };
}

/** Task views already worked out, by the files they are of: atm runs once per version of the data */
const viewCache = new Map<string, string>();

/**
 * GET api/v1/projects/<id>/tasks for a project holding `body` as its tasks.json and `archive` as its archive
 * (docs/multi-project-api.md §2.5): its meta and size, and each task with what atm-cli itself derives for it
 * (`atm list --derived --tolerant`, read as atm serve reads it), so the dashboard is tested against atm's rules, not
 * a copy of them (T-366): a malformed file is read as far as it can be, with its problems (T-377). A body that isn't a
 * task file at all is served as it is, as atm serve refuses it, so the dashboard's error handling sees it.
 */
export function asTaskViews(
  body: string,
  archive: string | null = null,
  archived = false,
  registered: readonly string[] = [],
): string {
  const key = JSON.stringify([body, archive, archived, registered, atmNow]);
  const cached = viewCache.get(key);
  if (cached !== undefined) return cached;
  const read = atmViews(body, archive, archived, registered);
  if (!read) return body;
  const views = JSON.stringify({ generated_at: '2026-01-01T00:00:00Z', bytes: body.length, ...read });
  viewCache.set(key, views);
  return views;
}

/** One list's tally (ATM-1221, atm-lib's `tally`) of the task views `json` holds, as atm serves them: counted by
 * their sprint and kind, with each filter's values, each once, by name; the backlog's last. A projection of what atm
 * derived for each task, so the header, the scope bar and the filters read what atm says */
function tallyOfViews(json: string | null): Record<string, unknown> {
  type View = {
    task: Record<string, unknown>;
    derived?: Record<string, unknown>;
  };
  const views = json ? ((JSON.parse(json) as { tasks?: View[] }).tasks ?? []) : [];
  const sprints = new Map<
    string | null,
    { sprint: string | null; tasks: number; open_in_closed: number; kinds: Record<string, number> }
  >();
  const groups = ['release', 'component', 'type', 'status', 'priority', 'label', 'agent', 'stage'];
  const values: Record<string, Map<string, number>> = Object.fromEntries(groups.map((g) => [g, new Map()]));
  const resolutions = new Map<string, number>();
  for (const { task, derived = {} } of views) {
    const met: Record<string, Set<string>> = Object.fromEntries(groups.map((g) => [g, new Set<string>()]));
    const add = (group: string, value: unknown) => {
      if (typeof value === 'string' && value) met[group].add(value);
    };
    const key = typeof derived.sprint === 'string' ? derived.sprint : null;
    const s = sprints.get(key) ?? {
      sprint: key,
      tasks: 0,
      open_in_closed: 0,
      kinds: { todo: 0, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 },
    };
    s.tasks++;
    if (derived.in_closed_sprint === true) s.open_in_closed++;
    const kind = typeof derived.kind === 'string' && derived.kind in s.kinds ? derived.kind : 'todo';
    s.kinds[kind]++;
    sprints.set(key, s);
    add('release', derived.effective_release);
    for (const c of Array.isArray(task.components) ? task.components : []) add('component', c);
    add('type', task.type);
    add('status', task.status);
    add('priority', derived.priority);
    for (const l of Array.isArray(task.labels) ? task.labels : []) add('label', l);
    add('agent', task.started_by ?? task.agent);
    add('stage', derived.stage);
    for (const g of groups) for (const v of met[g]) values[g].set(v, (values[g].get(v) ?? 0) + 1);
    if (typeof derived.resolution === 'string' && derived.resolution)
      resolutions.set(derived.resolution, (resolutions.get(derived.resolution) ?? 0) + 1);
  }
  const uses = (counts: Map<string, number>) => [...counts].map(([value, tasks]) => ({ value, tasks }));
  const created = views.map(({ task }) => Date.parse(String(task.created_at ?? ''))).filter((at) => !Number.isNaN(at));
  return {
    ...(created.length ? { first_created: new Date(Math.min(...created)).toISOString() } : {}),
    problems: views.reduce(
      (n, { derived = {} }) => n + (Array.isArray(derived.problems) ? derived.problems.length : 0),
      0,
    ),
    tasks: views.length,
    sprints: [...sprints.values()].sort((a, b) =>
      a.sprint === null ? 1 : b.sprint === null ? -1 : a.sprint < b.sprint ? -1 : a.sprint > b.sprint ? 1 : 0,
    ),
    values: Object.fromEntries(
      Object.entries(values).map(([g, counts]) => [
        g,
        uses(counts).sort((a, b) => (a.value < b.value ? -1 : a.value > b.value ? 1 : 0)),
      ]),
    ),
    resolutions: uses(resolutions),
  };
}

/** The page's filter groups, as atm-lib's filters name them (ATM-1234) */
const LIST_GROUPS = [
  'sprint',
  'release',
  'component',
  'type',
  'status',
  'priority',
  'stage',
  'label',
  'agent',
] as const;
type ListGroup = (typeof LIST_GROUPS)[number];

/** A view's values in a filter group, as atm-lib's filters judge them: its sprint, its effective release and priority,
 * its stage, who started it */
function groupValues(group: ListGroup, { task, derived = {} }: ServedView): string[] {
  const one = (v: unknown) => (typeof v === 'string' && v ? [v] : []);
  const list = (v: unknown) => (Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string' && !!x) : []);
  const of: Record<ListGroup, () => string[]> = {
    sprint: () => one(derived.sprint),
    release: () => one(derived.effective_release),
    component: () => list(task.components),
    type: () => one(task.type),
    status: () => one(task.status),
    priority: () => one(derived.priority),
    stage: () => one(derived.stage),
    label: () => list(task.labels),
    agent: () => one(task.started_by ?? task.agent),
  };
  return of[group]();
}

/** Whether a filter group of the tasks route's `query` keeps a view (atm-lib's `FilterGroups`): any of its values, the
 * sprints named or the backlog, `:none` a task with no label or component */
function groupKeeps(group: ListGroup, view: ServedView, query: URLSearchParams): boolean {
  const own = groupValues(group, view);
  const given = query.getAll(group).filter(Boolean);
  if (group === 'sprint') {
    const backlog = query.get('backlog') === 'true';
    if (!given.length && !backlog) return true;
    return (backlog && own.length === 0) || own.some((o) => given.includes(o));
  }
  if (!given.length) return true;
  return (own.length === 0 && given.includes(':none')) || own.some((o) => given.includes(o));
}

/** Whether the query's `only` (the tasks a key typed whole names, ATM-1235: by an ID, a key or an alias, any case, as
 * atm resolves them, ATM-1239) keeps a view: all, without */
function namedKeeps(view: ServedView, query: URLSearchParams): boolean {
  const only = query
    .getAll('only')
    .filter(Boolean)
    .map((r) =>
      r
        .trim()
        .replace(/^~(?=.)/, '')
        .toLowerCase(),
    );
  if (only.length === 0) return true;
  const names = [view.task.id, view.task.key, ...(Array.isArray(view.task.aliases) ? view.task.aliases : [])];
  return names.some((n) => only.includes(String(n ?? '').toLowerCase()));
}

/** Whether the query's `question_for_you` (ATM-1240, the inbox's Waiting on you) keeps a view, as atm-lib's
 * `has_question_for_you` decides (its tests have the rule): to do, an open issue in its conversation, left by no other
 * project; all, without */
function questionKeeps(view: ServedView, query: URLSearchParams): boolean {
  if (!['true', '1'].includes(query.get('question_for_you') ?? '')) return true;
  type Entry = { id?: string; reply_to?: string; issue?: boolean; resolved?: boolean };
  const comments = (Array.isArray(view.task.comments) ? view.task.comments : []) as Entry[];
  const open = comments
    .filter((c) => !c.reply_to && c.id)
    .some((first) => {
      let issue = false;
      for (const c of comments.filter((e) => e === first || e.reply_to === first.id)) {
        if (c.resolved) issue = false;
        else if (typeof c.issue === 'boolean') issue = c.issue;
      }
      return issue;
    });
  return view.derived?.kind === 'todo' && !view.task.from_project && open;
}

/** The tasks route's answer to a List query (ATM-1235) from the views `json` holds, as atm-lib answers it: the views
 * the query's groups keep (and its search, `found`: the IDs atm's search finds), in its order (`key`, `priority`; none:
 * the file's), its page, how many it keeps and those by kind. A projection of atm's views, as the tally's */
/** The tasks route's page of none (ATM-1218, `limit=0`) of the views `json` holds: what comes with them and their total,
 * none of them; an answer that isn't views (a test's broken body) as it is */
function withoutTasks(json: string): string {
  let answer: Record<string, unknown>;
  try {
    answer = JSON.parse(json) as Record<string, unknown>;
  } catch {
    return json;
  }
  if (!answer || typeof answer !== 'object' || !Array.isArray(answer.tasks)) return json;
  // Without the sprints and releases, which atm serves on routes of their own (ATM-1256)
  const rest = { ...answer };
  delete rest.sprints;
  delete rest.releases;
  return JSON.stringify({ ...rest, tasks: [], total: answer.tasks.length });
}

/** The sprints or the releases route's answer (ATM-1256) of the task views served: atm's own, as `atm task list
 * --derived --tolerant` prints them beside the tasks */
function asPlan(views: string, part: 'sprints' | 'releases'): string {
  const served = JSON.parse(views) as { sprints?: unknown; releases?: unknown };
  return JSON.stringify(
    part === 'sprints'
      ? (served.sprints ?? { sprints: [], backlog: 0, from_phases: false })
      : { releases: served.releases ?? [] },
  );
}

function asListPage(json: string, query: URLSearchParams, found: ReadonlySet<string> | null): string {
  const kept = viewsIn(json)
    .filter((v) => found === null || found.has(String(v.task.id)))
    .filter((v) => namedKeeps(v, query))
    .filter((v) => questionKeeps(v, query))
    .filter((v) => LIST_GROUPS.every((g) => groupKeeps(g, v, query)));
  const number = (v: ServedView) => (typeof v.task.number === 'number' ? v.task.number : Number.MAX_SAFE_INTEGER);
  const priority = (v: ServedView) => String(v.derived?.priority ?? '');
  const sort = query.get('sort');
  const ready = (v: ServedView) => (v.derived?.ready === true ? 0 : 1);
  // Newest first, a task without the time last (atm-common's `TaskOrder`)
  const newest = (field: string) => (a: ServedView, b: ServedView) => {
    const at = (v: ServedView) => (typeof v.task[field] === 'string' ? Date.parse(v.task[field] as string) : -Infinity);
    return at(b) - at(a) || 0;
  };
  // By number, else (before task keys) by ID read as a prefix and a number, as atm-common's key order
  const byKey = (a: ServedView, b: ServedView) =>
    number(a) - number(b) || String(a.task.id).localeCompare(String(b.task.id), undefined, { numeric: true });
  const phase = (v: ServedView) => (typeof v.task.phase === 'number' ? v.task.phase : Number.MAX_SAFE_INTEGER);
  const orders: Record<string, (a: ServedView, b: ServedView) => number> = {
    key: byKey,
    phase: (a, b) => phase(a) - phase(b) || byKey(a, b),
    priority: (a, b) => priority(a).localeCompare(priority(b)) || number(a) - number(b),
    ready_first: (a, b) => ready(a) - ready(b) || priority(a).localeCompare(priority(b)) || number(a) - number(b),
    recently_started: newest('started_at'),
    recently_completed: newest('completed_at'),
  };
  const ordered = sort && orders[sort] ? [...kept].sort(orders[sort]) : kept;
  const offset = Number(query.get('offset') ?? 0);
  const limit = Number(query.get('limit') ?? ordered.length);
  const kinds: Record<string, number> = { todo: 0, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 };
  for (const { derived = {} } of kept) {
    const kind = typeof derived.kind === 'string' && derived.kind in kinds ? derived.kind : 'todo';
    kinds[kind]++;
  }
  return JSON.stringify({
    ...parsedAnswer(json),
    tasks: ordered.slice(offset, offset + limit),
    total: kept.length,
    kinds,
  });
}

/** The facets of the tasks route's `query` (ATM-1234, atm-lib's `filter_facets`) over the views `json` holds: a view
 * every group keeps counts in each group's facet, one a single group misses in that group's alone */
function facetsOfViews(json: string | null, query: URLSearchParams, found: ReadonlySet<string> | null) {
  const counts = Object.fromEntries(
    LIST_GROUPS.map((g) => [g, { tasks: 0, values: new Map<string, number>(), none: 0 }]),
  ) as Record<ListGroup, { tasks: number; values: Map<string, number>; none: number }>;
  let matching = 0;
  const add = (group: ListGroup, view: ServedView) => {
    const facet = counts[group];
    facet.tasks++;
    const own = [...new Set(groupValues(group, view))];
    if (!own.length) facet.none++;
    for (const v of own) facet.values.set(v, (facet.values.get(v) ?? 0) + 1);
  };
  for (const view of viewsIn(json).filter(
    (v) => (found === null || found.has(String(v.task.id))) && namedKeeps(v, query),
  )) {
    const misses = LIST_GROUPS.filter((g) => !groupKeeps(g, view, query));
    if (misses.length === 0) {
      matching++;
      for (const g of LIST_GROUPS) add(g, view);
    } else if (misses.length === 1) add(misses[0], view);
  }
  const sorted = (values: Map<string, number>) =>
    [...values].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)).map(([value, tasks]) => ({ value, tasks }));
  return {
    matching,
    ...Object.fromEntries(
      LIST_GROUPS.map((g) => [g, { tasks: counts[g].tasks, values: sorted(counts[g].values), none: counts[g].none }]),
    ),
  };
}

/** The tasks route's query a command's `TaskFilters` say (the app's IPC: ATM-1234), as the route's own */
function queryOfFilters(filters: Record<string, unknown> | undefined): URLSearchParams {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(filters ?? {})) {
    if (Array.isArray(value)) for (const v of value) query.append(name, String(v));
    else if (value === true) query.set(name, 'true');
    else if (typeof value === 'string' || typeof value === 'number') query.set(name, String(value));
  }
  return query;
}

/** The one-task route's answer (ATM-1222, atm-lib's `task_detail`) for `key` among the working views and the
 * archive's served, as atm serves them: the task's view (by its key, an alias or its ID, any case), the tasks it links
 * in it (`derived.linked`, ATM-1239, as atm derived them); null for a key of no task */
function asTaskDetail(
  working: string | null,
  archived: string | null,
  key: string,
  body: string | null = null,
): string | null {
  type View = { task: Record<string, unknown> };
  const views = (json: string | null) => (json ? ((JSON.parse(json) as { tasks?: View[] }).tasks ?? []) : []);
  const wanted = key
    .trim()
    .replace(/^~(?=.)/, '')
    .toLowerCase();
  // A key with one of the project's earlier prefixes and its number names the task of that number
  const history = body ? ((JSON.parse(body) as { meta?: { key_history?: unknown } }).meta?.key_history ?? []) : [];
  const earlier = /^(.+)-(\d+)$/.exec(wanted);
  const number =
    earlier && Array.isArray(history) && history.some((p) => String(p).toLowerCase() === earlier[1])
      ? Number(earlier[2])
      : null;
  const names = (v: View) =>
    [v.task.id, v.task.key, ...(Array.isArray(v.task.aliases) ? v.task.aliases : [])].map((n) =>
      String(n ?? '').toLowerCase(),
    );
  const found = [...views(working), ...views(archived)].find(
    (v) => names(v).includes(wanted) || (number !== null && v.task.number === number),
  );
  if (!found) return null;
  // A store that keeps no archive (sidedb, ATM-1216) links no archived task: the views were derived on files
  if (archived === null) {
    const derived = (found as { derived?: { linked?: { archived?: boolean }[] } }).derived;
    if (derived?.linked) derived.linked = derived.linked.filter((l) => !l.archived);
  }
  return JSON.stringify(found);
}

/** The graph route's answer (ATM-1224, atm-lib's `task_graph`) for the working views and the archive's served: each
 * task's node, what the graph and its filters read of its view. A projection of atm's views, as the tally's */
function asGraph(working: string | null, archived: string | null): string {
  const nodes = (json: string | null) => viewsIn(json).map(graphNode);
  return JSON.stringify({ working: nodes(working), archived: nodes(archived) });
}

type ServedView = { task: Record<string, unknown>; derived?: Record<string, unknown> };
/** The last answers parsed, by their text: the fixture plays atm, which reads its tasks once, so a page or a tally asked
 * of the same views costs no parse of them all (ATM-1238: the List's groups, each a request, are answered in turn).
 * What it holds is only read */
const parsedAnswers = new Map<string, Record<string, unknown>>();
function parsedAnswer(json: string): Record<string, unknown> {
  const known = parsedAnswers.get(json);
  if (known) return known;
  const answer = JSON.parse(json) as Record<string, unknown>;
  if (parsedAnswers.size >= 16) parsedAnswers.delete(parsedAnswers.keys().next().value!);
  parsedAnswers.set(json, answer);
  return answer;
}
const viewsIn = (json: string | null): ServedView[] =>
  json ? (((parsedAnswer(json) as { tasks?: ServedView[] }).tasks ?? []) as ServedView[]) : [];
const setField = (name: string, value: unknown) => (value === undefined || value === null ? {} : { [name]: value });

/** A view's graph node (atm-lib's `node_of`) */
function graphNode({ task, derived = {} }: ServedView): Record<string, unknown> {
  const list = (value: unknown) => (Array.isArray(value) ? value.filter((v) => typeof v === 'string') : []);
  return {
    id: task.id,
    ...setField('key', task.key),
    name: task.name ?? '',
    ...setField('type', task.type),
    ...setField('status', task.status),
    ...setField('kind', derived.kind),
    priority: derived.priority,
    ...setField('sprint', derived.sprint),
    ...setField('release', derived.effective_release),
    ...setField('stage', derived.stage),
    labels: list(task.labels),
    components: list(task.components),
    ...setField('agent', task.started_by ?? task.agent),
    dependencies: list(task.dependencies).filter((d) => !/^[0-9a-f]{8}:/i.test(d)),
  };
}

/** The history route's answer (ATM-1232, atm-lib's `task_history`) for the working views and the archive's served:
 * each task's graph node with its times, rounds, blocks, work, who finished it and how it ended. A projection of atm's
 * views, as the graph's */
function asHistory(working: string | null, archived: string | null): string {
  const times = [
    'created_at',
    'updated_at',
    'started_at',
    'review_requested_at',
    'blocked_at',
    'completed_at',
    'skipped_at',
    'waiting_on',
    'completed_by',
  ];
  const nodes = (json: string | null) =>
    viewsIn(json).map((view) => {
      const { task, derived = {} } = view;
      const list = (value: unknown) => (Array.isArray(value) && value.length ? value : undefined);
      return {
        ...graphNode(view),
        ...Object.fromEntries(times.flatMap((t) => (task[t] == null ? [] : [[t, task[t]]]))),
        ...(task.with === 'user' ? { with_user: true } : {}),
        ...setField('resolution', derived.resolution),
        ...setField('work', derived.work),
        agent_work: derived.agent_work === true,
        ...setField('reviews', list(task.reviews)),
        ...setField('blocks', list(task.blocks)),
      };
    });
  return JSON.stringify({ working: nodes(working), archived: nodes(archived) });
}

/** The work route's answer (ATM-1231, atm-lib's `agent_work`) for the working views and the archive's served: each
 * task that holds work, its graph node with its work and who finished it. A projection of atm's views, as the graph's */
function asWork(working: string | null, archived: string | null): string {
  const nodes = (json: string | null) =>
    viewsIn(json)
      .filter(({ derived = {} }) => derived.work)
      .map((view) => ({
        ...graphNode(view),
        work: view.derived!.work,
        ...setField('completed_by', view.task.completed_by),
      }));
  return JSON.stringify({ working: nodes(working), archived: nodes(archived) });
}

/** The tally route's answer (ATM-1221) for the working views and the archive's served, each list with the facets of
 * the tasks route's `query` (ATM-1234; `found`, the IDs its search finds in each list) */
function asTally(
  working: string | null,
  archived: string | null,
  query: URLSearchParams = new URLSearchParams(),
  found: { working: ReadonlySet<string> | null; archived: ReadonlySet<string> | null } = {
    working: null,
    archived: null,
  },
): string {
  return JSON.stringify({
    working: { ...tallyOfViews(working), facets: facetsOfViews(working, query, found.working) },
    archived: { ...tallyOfViews(archived), facets: facetsOfViews(archived, query, found.archived) },
  });
}

/** The time atm counts by in this test (its `ATM_NOW`, which a debug build heeds), or the real time: what atm says by
 * the day (a sprint's days to its due date, ATM-720) is then as of the page's fixed clock. Reset after each test */
let atmNow: string | undefined;

/** Run the fixture's atm at `at` (a spec that fixes the page's clock, `page.clock.setFixedTime`, sets it too) */
export function atmNowFor(at: Date | undefined) {
  atmNow = at ? at.toISOString().replace(/\.\d{3}Z$/, 'Z') : undefined;
}

/** The environment atm runs in for the fixture: its own state folder, and the test's clock */
const atmEnv = (dir: string) => ({
  ...process.env,
  ATM_STATE_DIR: path.join(dir, '.atm-state'),
  GIT_CEILING_DIRECTORIES: os.tmpdir(),
  ...(atmNow ? { ATM_NOW: atmNow } : {}),
});

/** atm's tolerant read of the files (`atm task list --derived --tolerant`: meta, tasks, problems; with `archived`, the
 * archive's tasks, T-372), or null when even that refuses them (not a task file). The `registered` projects' task
 * files are registered in atm's state for the read, so it finds their tasks a reference names (ADR-007 §7, T-549) */
function atmViews(
  body: string,
  archive: string | null,
  archived = false,
  registered: readonly string[] = [],
): Record<string, unknown> | null {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'atm-views-'));
  const env = atmEnv(dir);
  const others: string[] = [];
  try {
    mkdirSync(path.join(dir, '.agentic-task-manager'));
    writeFileSync(path.join(dir, '.agentic-task-manager/tasks.json'), body);
    if (archive !== null) writeFileSync(path.join(dir, '.agentic-task-manager/tasks-archive.json'), archive);
    for (const other of registered) {
      const folder = mkdtempSync(path.join(os.tmpdir(), 'atm-other-'));
      others.push(folder);
      mkdirSync(path.join(folder, '.agentic-task-manager'));
      writeFileSync(path.join(folder, '.agentic-task-manager/tasks.json'), other);
      const [program, ...args] = atm(['workspace', 'add-project', 'default', folder]);
      const added = spawnSync(program, args, { cwd: dir, encoding: 'utf8', env });
      if (added.status !== 0) throw new Error(`atm workspace add-project failed: ${added.stderr}`);
    }
    const [program, ...args] = atm(['task', 'list', '--derived', '--tolerant', ...(archived ? ['--archived'] : [])]);
    const r = spawnSync(program, args, {
      cwd: dir,
      encoding: 'utf8',
      maxBuffer: 256 << 20, // thousands of archived tasks are megabytes of JSON (the default, 1 MB, cuts them off)
      env,
    });
    if (r.status === 0) return JSON.parse(r.stdout) as Record<string, unknown>;
    // Only what isn't a task file at all may be refused; anything else is a failure to see, not to serve around
    let data: unknown = null;
    try {
      data = JSON.parse(body);
    } catch {
      return null;
    }
    if (!data || typeof data !== 'object' || !Array.isArray((data as TasksData).tasks)) return null;
    throw new Error(`atm task list --derived failed: ${r.error?.message ?? r.stderr}`);
  } finally {
    for (const folder of [dir, ...others]) rmSync(folder, { recursive: true, force: true });
  }
}

/** A search on the tasks route (ATM-1214), as atm answers it: the views of the tasks `atm task list --search` finds
 * (the archive's with `archived`), or its words for a text that isn't a search */
function atmSearch(
  body: string,
  archive: string | null,
  archived: boolean,
  text: string,
): { views: string } | { refused: string } {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'atm-search-'));
  try {
    mkdirSync(path.join(dir, '.agentic-task-manager'));
    writeFileSync(path.join(dir, '.agentic-task-manager/tasks.json'), body);
    if (archive !== null) writeFileSync(path.join(dir, '.agentic-task-manager/tasks-archive.json'), archive);
    const [program, ...args] = atm([
      'task',
      'list',
      '--derived',
      '--tolerant',
      '--search',
      text,
      ...(archived ? ['--archived'] : []),
    ]);
    const r = spawnSync(program, args, { cwd: dir, encoding: 'utf8', env: atmEnv(dir) });
    if (r.status === 0) {
      const read = JSON.parse(r.stdout) as Record<string, unknown>;
      return { views: JSON.stringify({ generated_at: '2026-01-01T00:00:00Z', bytes: body.length, ...read }) };
    }
    if (r.status === 2) return { refused: r.stderr.replace(/^atm: /, '').trim() };
    throw new Error(`atm task list --search failed: ${r.error?.message ?? r.stderr}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** The task an inbox item is, as `atm db migrate` writes it (atm-common's `InboxItem::to_task`, ATM-1170): its text
 * its description and its first line its name, its state its status, its thread its conversation */
function itemTask(item: FixtureInboxItem, at: string): Record<string, unknown> {
  const number = Number(item.id.slice(3));
  const created = item.created_at ?? at;
  const comments: Record<string, unknown>[] = [];
  const threads = new Map<string, string>();
  for (const reply of item.replies ?? []) {
    const id = `c${comments.length + 1}`;
    const thread = reply.kind === 'answer' ? threads.get(reply.answers ?? '') : undefined;
    if (reply.kind === 'answer' && !thread) continue;
    comments.push({
      id,
      at: created,
      ...(reply.by ? { by: reply.by } : {}),
      text: reply.body,
      ...(thread ? { reply_to: thread, issue: false } : { issue: reply.kind === 'question' }),
    });
    if (reply.kind === 'question') threads.set(reply.id, id);
  }
  const name =
    item.text
      .split('\n')
      .find((l) => l.trim())
      ?.trim() ?? '';
  return {
    id: `00000000-0000-4000-8000-${String(number).padStart(12, '0')}`,
    number,
    name,
    description: item.text,
    status: item.state,
    created_at: created,
    ...(item.created_by ? { created_by: item.created_by } : {}),
    ...(item.from_project ? { from_project: item.from_project } : {}),
    ...(item.state === 'injected' ? { completed_at: created } : {}),
    ...(item.state === 'discarded'
      ? {
          skipped_at: created,
          notes: item.reason ? [{ at: created, kind: 'outcome', text: item.reason }] : [],
        }
      : {}),
    ...(comments.length ? { comments } : {}),
  };
}

/** The inbox collection's task file of `items` (ATM-1172), its format and key the project's `body` has */
export function inboxFile(body: string, items: readonly FixtureInboxItem[]): string {
  const meta = (JSON.parse(body) as { meta?: Record<string, unknown> }).meta ?? {};
  const next = Math.max(0, ...items.map((i) => Number(i.id.slice(3)))) + 1;
  return JSON.stringify({
    meta: {
      collection: 'inbox',
      next_number: next,
      ...(meta.format !== undefined ? { format: meta.format } : {}),
      ...(meta.key !== undefined ? { key: meta.key } : {}),
    },
    tasks: items.map((i) => itemTask(i, '2026-01-01T00:00:00Z')),
  });
}

/**
 * GET api/v1/projects/<id>/tasks?collection=inbox (ATM-1172) for a project holding `body` as its tasks.json and
 * `inbox` as its inbox.json: the inbox's items as task views, atm's own (`atm task list --collection inbox --derived`)
 */
export function asInboxViews(body: string, inbox: string): string {
  const key = JSON.stringify(['inbox', body, inbox, atmNow]);
  const cached = viewCache.get(key);
  if (cached !== undefined) return cached;
  const dir = mkdtempSync(path.join(os.tmpdir(), 'atm-inbox-'));
  try {
    mkdirSync(path.join(dir, '.agentic-task-manager'));
    writeFileSync(path.join(dir, '.agentic-task-manager/tasks.json'), body);
    writeFileSync(path.join(dir, '.agentic-task-manager/inbox.json'), inbox);
    const [program, ...args] = atm(['task', 'list', '--collection', 'inbox', '--derived', '--tolerant']);
    const r = spawnSync(program, args, { cwd: dir, encoding: 'utf8', maxBuffer: 64 << 20, env: atmEnv(dir) });
    if (r.status !== 0) throw new Error(`atm task list --collection inbox failed: ${r.error?.message ?? r.stderr}`);
    // The route's snapshot names its collection and what its policy turns on (none for the inbox), as atm serve's does
    const views = JSON.stringify({
      generated_at: '2026-01-01T00:00:00Z',
      bytes: inbox.length,
      collection: 'inbox',
      features: [],
      ...(JSON.parse(r.stdout) as Record<string, unknown>),
    });
    viewCache.set(key, views);
    return views;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** Whether `body` is a task file atm reads (an object with a list of tasks) */
function isTaskFile(body: string): boolean {
  try {
    const data = JSON.parse(body) as unknown;
    return !!data && typeof data === 'object' && Array.isArray((data as TasksData).tasks);
  } catch {
    return false;
  }
}

/** Stats already worked out, by the files and the query they are of */
const statsCache = new Map<string, string>();

/**
 * GET …/projects/<id>/stats for a project holding `body` (and `archive`), with the slice and period `query` asks
 * (ATM-722): atm-cli's own (`atm project stats`), so the dashboard is tested against atm's rules, not a copy of them.
 */
export function asStats(body: string, archive: string | null, query: URLSearchParams): string {
  const key = JSON.stringify([body, archive, query.toString(), atmNow]);
  const cached = statsCache.get(key);
  if (cached !== undefined) return cached;
  const dir = mkdtempSync(path.join(os.tmpdir(), 'atm-stats-'));
  try {
    mkdirSync(path.join(dir, '.agentic-task-manager'));
    writeFileSync(path.join(dir, '.agentic-task-manager/tasks.json'), body);
    if (archive !== null) writeFileSync(path.join(dir, '.agentic-task-manager/tasks-archive.json'), archive);
    const slice = (query.get('tasks') ?? '').split(',').filter(Boolean);
    const args = [
      'project',
      'stats',
      ...slice.flatMap((id) => ['--task', id]),
      ...(query.get('from') ? ['--from', query.get('from')!] : []),
      ...(query.get('to') ? ['--to', query.get('to')!] : []),
    ];
    const [program, ...rest] = atm(args);
    const r = spawnSync(program, rest, { cwd: dir, encoding: 'utf8', maxBuffer: 64 << 20, env: atmEnv(dir) });
    if (r.status !== 0) throw new Error(`atm project stats failed: ${r.error?.message ?? r.stderr}`);
    const answer = JSON.stringify({ generated_at: '2026-01-01T00:00:00Z', ...JSON.parse(r.stdout) });
    statsCache.set(key, answer);
    return answer;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** Timelines already worked out, by the files and the window they are of */
const timelineCache = new Map<string, string>();

/**
 * GET …/projects/<id>/timeline for a project holding `body` (and `archive`), for the window and bucket `query` asks
 * (ATM-816): atm-cli's own (`atm project timeline --json`), so the page is tested against atm's answer.
 */
export function asTimeline(body: string, archive: string | null, query: URLSearchParams): string {
  const key = JSON.stringify([body, archive, query.toString(), atmNow]);
  const cached = timelineCache.get(key);
  if (cached !== undefined) return cached;
  const dir = mkdtempSync(path.join(os.tmpdir(), 'atm-timeline-'));
  try {
    mkdirSync(path.join(dir, '.agentic-task-manager'));
    writeFileSync(path.join(dir, '.agentic-task-manager/tasks.json'), body);
    if (archive !== null) writeFileSync(path.join(dir, '.agentic-task-manager/tasks-archive.json'), archive);
    const args = ['project', 'timeline', '--json'];
    for (const name of ['from', 'to', 'bucket']) if (query.get(name)) args.push(`--${name}`, query.get(name)!);
    const [program, ...rest] = atm(args);
    const r = spawnSync(program, rest, { cwd: dir, encoding: 'utf8', maxBuffer: 64 << 20, env: atmEnv(dir) });
    if (r.status !== 0) throw new Error(`atm project timeline failed: ${r.error?.message ?? r.stderr}`);
    timelineCache.set(key, r.stdout);
    return r.stdout;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** The id of the project the fixture serves by default */
export const FIXTURE_PROJECT = 'fixture';

/**
 * This checkout's atm (`cargo build` first), as tests/scripts runs it (T-478), or `ATM_E2E_BIN`: the Docker screenshot
 * scripts run a Linux build of it there (`pnpm run build:atm-linux`, into `target/linux/`; T-485)
 */
const ATM = process.env.ATM_E2E_BIN
  ? path.resolve(process.env.ATM_E2E_BIN)
  : path.resolve(import.meta.dirname, `../../../target/debug/${process.platform === 'win32' ? 'atm.exe' : 'atm'}`);

/** The command line that runs atm with `args` */
function atm(args: string[]): string[] {
  return [ATM, ...args];
}

/** What atm serve would list as the summary of a project holding `body` as its tasks.json: atm-cli's own
 * (`atm project summary`), so the dashboard's Next up is tested against atm's rule, not a copy of it (T-321) */
function atmSummary(body: string): Record<string, unknown> {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'atm-summary-'));
  try {
    mkdirSync(path.join(dir, '.agentic-task-manager'));
    writeFileSync(path.join(dir, '.agentic-task-manager/tasks.json'), body);
    const [program, ...args] = atm(['project', 'summary']);
    const r = spawnSync(program, args, {
      cwd: dir,
      encoding: 'utf8',
      env: { ...atmEnv(dir), GIT_CEILING_DIRECTORIES: path.dirname(dir) },
    });
    if (r.status !== 0) throw new Error(`atm project summary failed: ${r.stderr}`);
    return JSON.parse(r.stdout) as Record<string, unknown>;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

/** The summary atm serve would give a project holding `data` (a fixture by name or inline tasks): atm-cli's own */
export function atmSummaryOf(data: string | TasksData): Record<string, unknown> {
  return atmSummary(toBody(data));
}

/** A project summary as api/projects gives it (docs/multi-project-api.md 3.2), with chosen fields */
export function summary(fields: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    total: 10,
    done: 4,
    skipped: 0,
    percent: 40,
    active_sprint: null,
    recent_sprints: null,
    agents_working: 0,
    working: [],
    next: [],
    last_done: null,
    git: { branch: null, pr: null },
    needs_you: { review: 0, blocked_on_user: 0 },
    last_activity: '2026-01-01T00:00:00Z',
    completions_14d: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 0, 1],
    progress: { done: 4, total: 10, open_releases: [], done_days: [], burndown: [], forecast: null },
    ...fields,
  };
}

/** A sprint's numbers as a project's summary gives them (recent_sprints, active_sprint) */
export function sprintNumbers(
  id: string,
  done: number,
  total: number,
  state: 'planned' | 'active' | 'closed' = 'planned',
): Record<string, unknown> {
  return { id, state, due: null, release: null, done, total, percent: Math.round((100 * done) / total) };
}

/** A board card as a project's summary gives it (docs/multi-project-api.md 3.3) */
export function boardCard(id: string, name: string, fields: Record<string, unknown> = {}): Record<string, unknown> {
  return { id, name, type: 'feature', sprint: null, priority: 'P2', labels: [], ...fields };
}

type BoardColumnId = 'todo' | 'active' | 'review' | 'blocked' | 'done';

/** A project summary's board: the given columns' cards, the rest empty; `counts` says how many a column has in all
 * (more than its cards: "+ N more"), else as many as its cards */
export function board(
  columns: Partial<Record<BoardColumnId, unknown[]>>,
  counts: Partial<Record<BoardColumnId, number>> = {},
): Record<string, unknown> {
  return Object.fromEntries(
    (['todo', 'active', 'review', 'blocked', 'done'] as const).map((id) => {
      const cards = columns[id] ?? [];
      return [id, { count: counts[id] ?? cards.length, cards }];
    }),
  );
}

interface CommentFake {
  id: string;
  author: string;
  resolved: boolean | null;
  poke?: boolean;
  editable?: boolean;
  replies?: CommentFake[];
}
type Answer = { ok: boolean; why?: string };
export interface ReviewPageFake {
  review: { status: string };
  you: string;
  chains: { comments: CommentFake[] }[];
  can?: Record<string, Answer>;
}

/** atm's answers on a review's page (ATM-633, ATM-723, ATM-1111), as the fixture plays atm: what its reader may do
 * (`can`: on an ended review no decision, only reopening, as a person; Approve not while a comment is open, ATM-1135; sent
 * back only while waiting; rounds the author's, whom the fixture's reader never is) and which comments they may edit
 * (`editable`: their own, not a poke, whatever the review's status). What the page gives is kept: a test's own `can`
 * answers, its own `editable` */
function withAtmAnswers(reference: string, page: ReviewPageFake): ReviewPageFake {
  const status = page.review.status;
  const ended = status === 'approved' || status === 'closed';
  const all = (cs: CommentFake[]): CommentFake[] => cs.flatMap((c) => [c, ...all(c.replies ?? [])]);
  const open = page.chains.flatMap((ch) => all(ch.comments)).filter((c) => c.resolved === false);
  const no = (why: string): Answer => ({ ok: false, why });
  const decisions = ['approve', 'request_changes', 'comment', 'round', 'close'];
  const can: Record<string, Answer> = ended
    ? {
        ...Object.fromEntries(decisions.map((a) => [a, no(`${reference} is ${status}: it can’t be changed`)])),
        reopen: { ok: true },
      }
    : {
        // A live review is commented on and closed, never approved (ATM-1123)
        approve:
          status === 'live'
            ? no(`${reference} is live: it can’t be approved`)
            : open.length
              ? no(`${reference} can’t be approved while comments are open: ${open.map((c) => c.id).join(', ')}`)
              : { ok: true },
        request_changes:
          status === 'waiting'
            ? { ok: true }
            : no(`${reference} is ${status.replace('_', ' ')}: it can’t be sent back`),
        comment: { ok: true },
        round: no(`only ${reference}’s author adds its rounds`),
        close: { ok: true },
        reopen: no(`${reference} is ${status.replace('_', ' ')}: it can’t be reopened`),
        baseline:
          status === 'live'
            ? { ok: true }
            : no(`${reference} is ${status.replace('_', ' ')}: it can’t change its baseline`),
      };
  const mark = (c: CommentFake): CommentFake => ({
    ...c,
    editable: c.editable ?? (!c.poke && c.author === page.you),
    replies: (c.replies ?? []).map(mark),
  });
  return {
    ...page,
    can: { ...can, ...page.can },
    // In the view (ATM-725) unless the test says it is on another round: the fixture serves one page for every view
    chains: page.chains.map((ch) => ({ in_view: true, ...ch, comments: ch.comments.map(mark) })),
  };
}

/** A reviews list with atm's `ended` on each entry (ATM-714), as the fixture plays atm: approved or closed, unless the
 * entry gives its own */
function withEnded(list: unknown): unknown {
  const reviews = (list as { reviews?: { review: { status: string }; ended?: boolean }[] } | null)?.reviews;
  if (!Array.isArray(reviews)) return list;
  return {
    ...(list as object),
    reviews: reviews.map((e) => ({ ended: ['approved', 'closed'].includes(e.review.status), ...e })),
  };
}

/** A channel's ID in an app command's arguments: `__CHANNEL__:<id>` as Tauri sends it, or the Channel itself (its
 * `id`) as Playwright passes it */
function channelId(channel: unknown): number {
  return Number(typeof channel === 'string' ? channel.split(':')[1] : (channel as { id?: unknown } | null)?.id);
}

export function loadFixture(name: string): TasksData {
  return JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'));
}

const toBody = (data: string | TasksData) => JSON.stringify(typeof data === 'string' ? loadFixture(data) : data);

/**
 * A review's page as atm serves it for the view asked (`?round=&against=`): the round and the round against are the
 * ones asked, as atm's are, when no page of that round was set (CR-487 c15: the range shows what was asked). A live
 * review's view (`now`) and a page without a view are served as they are
 */
function echoedView(page: unknown, url: URL): unknown {
  const round = Number(url.searchParams.get('round'));
  const view = (page as { view?: { now?: unknown } } | undefined)?.view;
  if (!page || !view || view.now || !Number.isInteger(round) || round < 1) return page;
  const against = Number(url.searchParams.get('against'));
  return { ...page, view: { ...view, round, against: Number.isInteger(against) && against > 0 ? against : null } };
}

/**
 * Plays atm serve for the dashboard: api/projects lists one project by default (its id is the served data's meta.id,
 * else FIXTURE_PROJECT), more with addProject(), and each project's tasks.json, claims.json, tasks-archive.json and
 * worktrees.json (the last three a 404 by default) are served under p/<id>/.
 */
export class TasksServer {
  private body: string | null = null;
  private status = 200;
  private claimsBody: string | null = null;
  private archiveBody: string | null = null;
  private worktreesBody: string | null = null;
  /** Projects besides the default one: their tasks.json and summary, by id */
  private others = new Map<string, { name: string; body: string; summary: Record<string, unknown> | null }>();
  /** Projects atm itself finds registered when it works out the default project's task views (ADR-007 §7): their
   * tasks.json. The page isn't told of them: a reference to one of their tasks is shown from what atm read there */
  private registeredBodies: string[] = [];
  /** Registered projects whose folder is gone: their names, by id */
  private gone = new Map<string, string>();
  /** Projects with a logo: the SVG served at p/<id>/logo, by id; null lists one that fails to load */
  private logos = new Map<string, string | null>();
  private listed = true;
  /** Whether api/projects gives the default project atm's own summary of what it serves (withAtmSummary) */
  private summarized = false;
  /** How many times tasks-archive.json was fetched (it is loaded only when a view needs it) */
  archiveRequests = 0;
  /** The searches of the project's tasks the page asked atm for (ATM-1214), each its text, "(archived)" after an
   * archive's */
  taskSearches: string[] = [];
  // Like atm serve: each version of the file has an ETag, and a request that already has it gets a 304 (D-5.1)
  private version = 0;
  requests = 0;
  /** How many requests were answered 304 Not Modified */
  notModified = 0;
  /** The queries api/search was asked, in order */
  searches: string[] = [];
  /** The default project's files for the document viewer, by path: the documents route's answer, or a refusal */
  private documents = new Map<string, { status: number; body: unknown; version: number }>();
  /** The paths the documents route was asked for, in order, and how many were answered 304 */
  documentRequests: string[] = [];
  documentsNotModified = 0;

  /** Serve a file of the default project through the documents route (a new version when it is set again) */
  setDocument(doc: { path: string } & Record<string, unknown>) {
    const version = (this.documents.get(doc.path)?.version ?? 0) + 1;
    this.documents.set(doc.path, { status: 200, body: doc, version });
  }

  /** The default project's image files the files route serves, by path; the paths it was asked for, in order */
  private images = new Map<string, { contentType: string; body: Buffer }>();
  fileRequests: string[] = [];

  /** Serve an image of the default project through the files route; with `at`, as that revision has it (`&at=`) */
  setImage(path: string, contentType: string, body: Buffer, at?: string) {
    this.images.set(at ? `${at}:${path}` : path, { contentType, body });
  }

  /** The default project's documents' listing (the documents route without a path, ATM-766): the one a test sets,
   * else made from the documents set (`setDocument`), each by its title or file name, tracked; the searches it was
   * asked for, in order ('' for every document) */
  private documentList: { documents: unknown[]; submodules: unknown[]; more: number; git: boolean } | null = null;
  documentListRequests: string[] = [];
  /** The timelines asked for (ATM-817): each request's window and bucket, as its query */
  timelineRequests: string[] = [];
  setDocumentList(listing: { documents: unknown[]; submodules?: unknown[]; more?: number; git?: boolean }) {
    this.documentList = { submodules: [], more: 0, git: true, ...listing };
  }
  private listedDocuments(q: string) {
    const all = this.documentList ?? {
      documents: [...this.documents.entries()]
        .filter(([, d]) => d.status === 200 && /\.(md|markdown)$/.test((d.body as { path: string }).path))
        .map(([path, d]) => {
          const body = d.body as { title?: string; document?: string; modified_at?: string; tracked?: boolean };
          const heading = /^#\s+(.+)$/m.exec(body.document ?? '')?.[1];
          return {
            path,
            title: body.title ?? heading ?? path.split('/').pop(),
            bytes: (body.document ?? '').length,
            modified_at: body.modified_at ?? '2026-11-20T10:00:00Z',
            tracked: body.tracked ?? true,
          };
        }),
      submodules: [],
      more: 0,
      git: true,
    };
    const query = q.toLowerCase();
    const documents = query
      ? (all.documents as { path: string; title: string }[]).filter(
          (d) => d.path.toLowerCase().includes(query) || d.title.toLowerCase().includes(query),
        )
      : all.documents;
    return { ...all, documents, more: query ? 0 : all.more };
  }

  /** Answer the documents route for `path` with an error, as atm serve refuses a file */
  refuseDocument(path: string, status: number, error: string) {
    this.documents.set(path, { status, body: { error }, version: 0 });
  }

  // The default project's reviews (ATM-574): the list, each review's page by reference (for any view: the view asked
  // for is recorded), each round's sides' files by revision, and the changes the page sent
  private reviewList: unknown = { reviews: [], you: 'Ana' };
  private reviewPages = new Map<string, unknown>();
  private revisionDocuments = new Map<string, unknown>();
  /** The reviews list's queries and the reviews' pages asked for (`CR-7?round=2&against=1`), in order */
  reviewRequests: string[] = [];
  /** The changes the page sent: method, path past `reviews`, body, and its session token; a remote project's, the
   * machine it went to (ATM-1051) */
  reviewChanges: { method: string; path: string; body: unknown; session: string | undefined; machine?: string }[] = [];
  /** What the next changes are answered with: their status and body */
  private reviewChangeAnswer: { status: number; body: unknown } = { status: 201, body: { comment: 'c9' } };
  /** A review change is answered once this settles (ATM-787): a test holds it to see the page before atm answers */
  reviewChangesHeld: Promise<unknown> = Promise.resolve();

  /** The tasks' edits the page sent (ATM-1171): the task's key, the form, the session token */
  taskEdits: { key: string; body: Record<string, unknown>; session: string | undefined }[] = [];
  /** What the next edit is answered with, when not atm's (a refusal); none: the edit is made on the served tasks */
  taskEditRefusal: { status: number; error: string } | null = null;
  /** Each task's revisions as its store keeps them (ATM-1246), by key; none listed: a store that keeps none */
  taskRevisions = new Map<string, unknown>();
  /** The user's undo list as the fixture plays it (ATM-1246): each task's edits, as the fields' values before each */
  undoList = new Map<string, { done: Record<string, unknown>[]; undone: Record<string, unknown>[] }>();
  /** The undos and redos the page sent */
  undoRequests: { key: string; way: string }[] = [];

  /** The default project's inbox (ATM-762), and its archive, newest first; atm's rules for its changes, played */
  inbox: FixtureInboxItem[] = [];
  inboxArchive: FixtureInboxItem[] = [];
  /** What the default project's *Asked of you* answers (ATM-814): items it left in other projects, waiting on it */
  askedOfYou: { project: string; project_name: string; item: FixtureInboxItem }[] = [];
  /** The inbox's listings asked for (their URL), and the changes the page sent with their session token */
  inboxRequests: string[] = [];
  inboxChanges: { method: string; path: string; body: unknown; session: string | undefined }[] = [];

  /** The inbox's answer to an item added or moved, as atm's task routes and commands give it (ATM-1182):
   * `[status, body]` */
  private answerInbox(
    op: { add: string } | { move: [string, { status?: string; reason?: string }] },
  ): [number, unknown] {
    if ('add' in op) {
      if (!op.add.trim()) return [400, { error: 'an item needs some text' }];
      const next = Math.max(0, ...[...this.inbox, ...this.inboxArchive].map((i) => Number(i.id.slice(3)))) + 1;
      const item: FixtureInboxItem = {
        id: `IN-${next}`,
        text: op.add,
        state: 'created',
        created_at: '2026-11-24T09:00:00Z',
        created_by: 'Ana',
      };
      this.inbox.unshift(item);
      return [201, { item }];
    }
    const [key, move] = op.move;
    const id = /(IN-\d+)$/.exec(key)?.[1] ?? key;
    const item = this.inbox.find((i) => i.id === id);
    if (!item) return [404, { error: `no item ${key}` }];
    if (move.status === 'discarded' && item.state === 'created' && move.reason?.trim()) {
      Object.assign(item, { state: 'discarded', reason: move.reason });
      return [200, { item }];
    }
    if (move.status === 'created' && !move.reason && item.state === 'discarded') {
      item.state = 'created';
      delete item.reason;
      return [200, { item }];
    }
    return [403, { error: `${key} can't be ${move.status ?? 'moved'} now` }];
  }

  /** Serve the reviews list (`GET …/reviews`) */
  setReviews(list: unknown) {
    this.reviewList = withEnded(list);
    return this;
  }

  /** Another project's reviews list (ATM-575, the overview's Reviews over every project); one without is a 404 */
  private projectReviewLists = new Map<string, unknown>();
  setProjectReviews(project: string, list: unknown) {
    this.projectReviewLists.set(project, withEnded(list));
    return this;
  }

  /** Serve review `reference`'s page (`GET …/reviews/<CR>`), for any round, with atm's answers on it (`can`, each
   * comment's `editable`) unless the page gives its own */
  setReview(reference: string, page: unknown) {
    this.reviewPages.set(reference, withAtmAnswers(reference, page as ReviewPageFake));
    return this;
  }

  /** Serve review `reference`'s page as round `round` shows it, to an ask naming that round (`?round=N`), as atm
   * does; an ask naming none still gets `setReview`'s, the latest round's (ATM-979) */
  setReviewRound(reference: string, round: number, page: unknown) {
    this.reviewPages.set(`${reference}?round=${round}`, withAtmAnswers(reference, page as ReviewPageFake));
    return this;
  }

  /** Refuse review `reference`'s page as atm serve does (a reference two reviews share is a 400 naming both) */
  refuseReview(reference: string, status: number, error: string) {
    this.reviewRefusals.set(reference, { status, error });
    return this;
  }
  private reviewRefusals = new Map<string, { status: number; error: string }>();

  /** Serve review `reference`'s page again after `refuseReview` (ATM-1114: the feed back after it dropped) */
  acceptReview(reference: string) {
    this.reviewRefusals.delete(reference);
    return this;
  }

  /** What is behind line `line` of `path` as commit `at` has it (null: the working copy's), served by the annotations
   * route (ATM-1133) as atm answers `lines=<line>`; a line without one has nothing behind it */
  setLineAnnotations(path: string, at: string | null, line: number, answer: unknown) {
    this.lineAnnotations.set(`${path}@${at ?? ''}:${line}`, answer);
    return this;
  }
  private lineAnnotations = new Map<string, unknown>();
  /** The annotations asked for, as `path@at:lines` */
  annotationRequests: string[] = [];

  /** Serve a file as revision `revision` has it (`documents?path=&at=`) */
  setRevisionDocument(revision: string, doc: { path: string } & Record<string, unknown>) {
    this.revisionDocuments.set(`${revision}:${doc.path}`, doc);
    return this;
  }

  /** Answer the page's next review changes with `status` and `body` (a refusal, say) */
  answerReviewChanges(status: number, body: unknown) {
    this.reviewChangeAnswer = { status, body };
    return this;
  }

  constructor(private page: Page) {}

  private get meta(): Record<string, unknown> {
    return (this.body && this.status === 200 ? (JSON.parse(this.body) as TasksData).meta : undefined) ?? {};
  }

  /** The default project's id: its meta.id, as atm serve uses, else FIXTURE_PROJECT */
  get projectId(): string {
    return typeof this.meta.id === 'string' && this.meta.id ? this.meta.id : FIXTURE_PROJECT;
  }

  /** A summary of the default project chosen by the test (summary() makes one), over atm's own or none */
  private ownSummary: Record<string, unknown> | null = null;
  withOwnSummary(summary: Record<string, unknown>) {
    this.ownSummary = summary;
    return this;
  }

  /** The default workspace's order of its projects, once one was moved (ATM-904); until then, as they were added */
  private projectOrder: string[] | null = null;

  /** The project list api/projects answers with (summaries are null until a test needs them), in the workspace's
   * order */
  projectList() {
    const listed = this.addedList();
    const order = this.projectOrder;
    if (!order) return listed;
    const at = (id: string) => (order.includes(id) ? order.indexOf(id) : order.length);
    return [...listed].sort((a, b) => at(a.id) - at(b.id));
  }

  /** The projects as they were added */
  private addedList() {
    if (!this.listed) return [];
    const project = (id: string, name: string, summary: Record<string, unknown> | null = null) => ({
      id,
      name,
      path: `/projects/${id}`,
      missing: false,
      summary,
      logo: this.logos.has(id) ? `p/${id}/logo` : null,
    });
    const own = this.ownSummary ?? (this.summarized && this.body && this.status === 200 ? atmSummary(this.body) : null);
    return [
      project(this.projectId, typeof this.meta.project === 'string' ? this.meta.project : this.projectId, own),
      ...[...this.others].map(([id, p]) => project(id, p.name, p.summary)),
      ...[...this.gone].map(([id, name]) => ({ ...project(id, name), missing: true })),
    ];
  }

  /**
   * All projects' timeline for the window `query` asks (GET api/timeline, ATM-816): each listed project's sprints and
   * releases from atm's own answer for it, named by its key (else its name), as atm serve puts them together; one that
   * isn't a task file left out
   */
  allTimeline(query: URLSearchParams): string {
    let window = { from: query.get('from') ?? '', to: query.get('to') ?? '' };
    const projects = this.projectList()
      .filter((p) => !p.missing)
      .flatMap((p) => {
        const body = p.id === this.projectId ? this.body : (this.others.get(p.id)?.body ?? null);
        if (body === null || !isTaskFile(body)) return [];
        const own = JSON.parse(asTimeline(body, p.id === this.projectId ? this.archiveBody : null, query));
        window = { from: own.from, to: own.to };
        const key = (p.summary as { key?: string } | null)?.key;
        return [{ id: p.id, name: key || p.name, sprints: own.sprints, releases: own.releases }];
      });
    return JSON.stringify({ ...window, projects });
  }

  /** Workspaces besides `default` (api/v2/workspaces), and the one opened last; their projects aren't served */
  private workspaceList: string[] = [];
  private recentWorkspace = 'default';

  /** List more workspaces than `default` (the switcher shows), and which one was opened last (`/` opens it) */
  workspaces(ids: string[], recent = 'default') {
    this.workspaceList = ids;
    this.recentWorkspace = recent;
    return this;
  }

  /** The Workspaces screen's (ATM-844): each workspace's look, and the members of those besides `default` (whose are
   * the fixture's projects); the changes the page sent, in order */
  workspaceLooks = new Map<string, { name?: string; icon?: string; color?: string }>();
  workspaceMembers = new Map<string, { id: string; name: string; path: string; missing: boolean }[]>();
  workspaceChanges: { method: string; path: string; body: unknown; session: string | undefined }[] = [];
  /** When set, every workspace change is refused with this message, as atm refuses one (ATM-1093) */
  workspaceRefusal: string | null = null;

  /** A workspace's members as the fake has them */
  private membersOf(id: string) {
    if (id === 'default')
      return this.projectList().map((p) => ({ id: p.id, name: p.name, path: p.path, missing: !!p.missing }));
    return this.workspaceMembers.get(id) ?? [];
  }

  /** The list, each with its look and how many projects it lists */
  private workspaceSummary() {
    return ['default', ...this.workspaceList].map((id) => ({
      id,
      projects: this.membersOf(id).length,
      ...(this.workspaceLooks.get(id) ?? {}),
    }));
  }

  /** A workspaces' change (ATM-841), applied to the fake as atm-lib would: its answer's status and body */
  private changeWorkspaces(
    method: string,
    w: string | undefined,
    p: string | undefined,
    body: Record<string, unknown>,
  ) {
    if (this.workspaceRefusal !== null) return [400, { error: this.workspaceRefusal }] as const;
    const known = (id: string) => id === 'default' || this.workspaceList.includes(id);
    const look = (b: Record<string, unknown>) =>
      Object.fromEntries(
        (['name', 'icon', 'color'] as const).filter((k) => typeof b[k] === 'string').map((k) => [k, b[k] as string]),
      );
    if (method === 'POST' && w === undefined) {
      const id = String(body.id ?? '');
      if (known(id)) return [409, { error: `there is a workspace ${id} already` }] as const;
      this.workspaceList = [...this.workspaceList, id];
      this.workspaceLooks.set(id, look(body));
      return [201, { workspace: id, created: true, ...look(body) }] as const;
    }
    if (w === undefined || !known(w)) return [404, { error: 'unknown workspace' }] as const;
    if (method === 'PATCH' && p === undefined) {
      this.workspaceLooks.set(w, { ...(this.workspaceLooks.get(w) ?? {}), ...look(body) });
      const order = body.order as { before: string | null } | undefined;
      if (order) {
        const ids = ['default', ...this.workspaceList].filter((id) => id !== w);
        const at = order.before === null ? ids.length : ids.indexOf(order.before);
        ids.splice(at < 0 ? ids.length : at, 0, w);
        this.workspaceList = ids.filter((id) => id !== 'default');
      }
      return [200, { workspace: w, ...(this.workspaceLooks.get(w) ?? {}) }] as const;
    }
    if (method === 'DELETE' && p === undefined) {
      if (w === 'default') return [400, { error: "default can't be deleted" }] as const;
      this.workspaceList = this.workspaceList.filter((id) => id !== w);
      return [200, { workspace: w, deleted: true }] as const;
    }
    if (method === 'POST' && p === undefined) {
      const from = this.membersOf(String(body.workspace ?? '')).find((m) => m.id === body.project);
      if (!from) return [404, { error: `no project ${String(body.project)}` }] as const;
      const listed = this.membersOf(w);
      if (listed.some((m) => m.path === from.path)) return [200, { result: 'unchanged', project: from }] as const;
      this.workspaceMembers.set(w, [...listed, from]);
      return [201, { result: 'added', project: from }] as const;
    }
    if (method === 'PATCH' && p !== undefined) {
      // A project's place in the workspace's order (ATM-904): before another, or last
      const ids = w === 'default' ? this.projectList().map((m) => m.id) : this.membersOf(w).map((m) => m.id);
      const before = (body.before ?? null) as string | null;
      if (!ids.includes(p)) return [404, { error: `no project ${p} here` }] as const;
      if (before === p) return [400, { error: 'a project can’t go before itself' }] as const;
      if (before !== null && !ids.includes(before)) return [404, { error: `no project ${before} here` }] as const;
      const rest = ids.filter((id) => id !== p);
      rest.splice(before === null ? rest.length : rest.indexOf(before), 0, p);
      if (w === 'default') this.projectOrder = rest;
      else {
        const members = this.membersOf(w);
        this.workspaceMembers.set(
          w,
          rest.map((id) => members.find((m) => m.id === id)!),
        );
      }
      return [200, { workspace: w, projects: rest }] as const;
    }
    if (method === 'DELETE' && p !== undefined) {
      const listed = this.membersOf(w);
      const gone = listed.find((m) => m.id === p);
      if (!gone) return [404, { error: `no project ${p} in the workspace ${w}` }] as const;
      this.workspaceMembers.set(
        w,
        listed.filter((m) => m !== gone),
      );
      return [200, { removed: gone }] as const;
    }
    return [405, { error: 'not with this method' }] as const;
  }

  /** The user's customization as atm keeps it, and its revision (the `ETag`); the changes the page sent, in order */
  customization: unknown = EVERYTHING;
  /** Whether the user has kept a customization (ATM-961): false plays a new atm on an earlier version's data, until the
   * page keeps one */
  customizationKept = true;
  private customizationRevision = 1;
  customizationChanges: { body: unknown; ifMatch: string | undefined; session: string | undefined }[] = [];

  /** atm keeps `value` as the user's customization, and the page starts from it (its copy, before atm answers) */
  async customize(value: unknown) {
    this.customization = value;
    this.customizationRevision += 1;
    await this.page.addInitScript(
      ([key, copy]) => {
        try {
          localStorage.setItem(key, copy);
        } catch {
          // No storage: the page starts from the defaults until atm answers
        }
      },
      [CUSTOMIZATION_COPY_KEY, JSON.stringify(value)],
    );
    return this;
  }

  /** The customization's answer, as atm's route gives it */
  private answerCustomization(route: Route) {
    const request = route.request();
    const tag = `"r${this.customizationRevision}"`;
    if (request.method() === 'PUT') {
      const ifMatch = request.headers()['if-match'];
      const body: unknown = request.postDataJSON();
      this.customizationChanges.push({ body, ifMatch, session: request.headers()['x-atm-session'] });
      if (ifMatch && ifMatch !== tag)
        return route.fulfill({
          status: 409,
          contentType: 'application/json',
          body: JSON.stringify({ error: 'the customization changed since it was read' }),
        });
      this.customization = body;
      this.customizationKept = true;
      this.customizationRevision += 1;
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      headers: { ETag: `"r${this.customizationRevision}"` },
      body: JSON.stringify({
        generated_at: '2026-01-01T00:00:00Z',
        customization: this.customization,
        kept: this.customizationKept,
      }),
    });
  }

  async install() {
    // The page starts from every tab, as the specs before customization expect (ATM-903), unless a spec sets its own
    await this.page.addInitScript(
      ([key, copy]) => {
        try {
          if (localStorage.getItem(key) === null) localStorage.setItem(key, copy);
        } catch {
          // No storage: the page starts from the defaults until atm answers
        }
      },
      [CUSTOMIZATION_COPY_KEY, JSON.stringify(EVERYTHING)],
    );
    await this.page.route(CUSTOMIZATION, (route) => this.answerCustomization(route));
    await this.page.route(WORKSPACES, (route) =>
      route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          generated_at: '2026-01-01T00:00:00Z',
          workspaces: this.workspaceSummary(),
          recent: this.recentWorkspace,
        }),
      }),
    );
    // The page's waits for a change (ATM-1213): each held, as atm serve holds it, until the data changes (`use`) or a
    // test says it did (`changed`)
    await this.page.route(WAIT_FOR_CHANGES, (route) => {
      this.waitsForChanges++;
      return new Promise<void>((answer) => this.waiting.push(answer)).then(() =>
        route.fulfill({ status: 204, body: '' }).catch(() => {
          // The page ended the wait, or closed
        }),
      );
    });
    // The Workspaces screen's reads and changes (ATM-844, ATM-841)
    await this.page.route(WORKSPACE_MEMBERS, (route) => {
      const id = decodeURIComponent(WORKSPACE_MEMBERS.exec(route.request().url())![1]);
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          generated_at: '2026-01-01T00:00:00Z',
          members: this.membersOf(id),
          remote: this.remote,
        }),
      });
    });
    await this.page.route(WORKSPACE_CHANGES, (route) => {
      const request = route.request();
      if (!['POST', 'PATCH', 'DELETE'].includes(request.method())) return route.fallback();
      const [, w, p] = WORKSPACE_CHANGES.exec(request.url())!;
      const body = (request.postDataJSON() ?? {}) as Record<string, unknown>;
      this.workspaceChanges.push({
        method: request.method(),
        path: new URL(request.url()).pathname,
        body,
        session: request.headers()['x-atm-session'],
      });
      const [status, answer] = this.changeWorkspaces(
        request.method(),
        w && decodeURIComponent(w),
        p && decodeURIComponent(p),
        body,
      );
      return route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(answer) });
    });
    // Another workspace's list: none of the fixture's projects are in it (a change there is the workspaces' changes')
    await this.page.route(WORKSPACE_PROJECTS, (route) =>
      route.request().method() !== 'GET'
        ? route.fallback()
        : route.fulfill({
            status: 200,
            contentType: 'application/json',
            body: JSON.stringify({ generated_at: '2026-01-01T00:00:00Z', projects: [] }),
          }),
    );
    await this.page.route(PROJECTS_JSON, (route) =>
      route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          generated_at: '2026-01-01T00:00:00Z',
          projects: this.projectList(),
          remote: this.remote,
        }),
      }),
    );
    // A project's tasks: tasks.json as stored, and the v1 route the dashboard loads (docs/multi-project-api.md §2.5),
    // the same body as views, with the same ETag, status and counters
    const answerTasks = (route: Route, pattern: RegExp, wrap: (body: string) => string) => {
      const id = decodeURIComponent(pattern.exec(route.request().url())![1]);
      if (id !== this.projectId) {
        const other = this.others.get(id);
        return other
          ? route.fulfill({ status: 200, contentType: 'application/json', body: wrap(other.body) })
          : route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
      }
      this.requests++;
      const etag = `"v${this.version}"`;
      const headers = this.status === 200 ? { ETag: etag } : undefined;
      const body = this.status === 200 ? wrap(this.body ?? '') : (this.body ?? '');
      // Playwright's WebKit refuses to fulfill a 304 ("Cannot fulfill with redirect status"): there the whole body,
      // which the page reads as the same data
      const webkit = this.page.context().browser()?.browserType().name() === 'webkit';
      if (this.status === 200 && route.request().headers()['if-none-match'] === etag && !webkit) {
        this.notModified++;
        return route.fulfill({ status: 304, headers: { ETag: etag } });
      }
      return route.fulfill({ status: this.status, contentType: 'application/json', body, headers });
    };
    await this.page.route(TASKS_JSON, (route) => answerTasks(route, TASKS_JSON, (body) => body));
    await this.page.route(V1_TASKS, (route) => {
      const query = new URL(route.request().url()).searchParams;
      // A page of none (ATM-1218): what a project's page loads, the rest of the answer as the load's below
      const none = query.get('limit') === '0';
      // A page of a List query (ATM-1235): what its groups and its search keep, as atm answers it
      if (query.has('limit') && !none) {
        const answer = this.listAnswer(decodeURIComponent(V1_TASKS.exec(route.request().url())![1]), query);
        return route.fulfill({ status: answer.status, contentType: 'application/json', body: answer.body });
      }
      // ?search=: what atm's search finds (ATM-1214), a 400 with its words for a text that isn't one
      const search = query.get('search');
      if (search !== null && query.get('collection') !== 'inbox') {
        const mine = decodeURIComponent(V1_TASKS.exec(route.request().url())![1]) === this.projectId;
        const archived = query.get('archived') === 'true';
        if (!mine || this.body === null || (archived && this.archiveBody === null))
          return route.fulfill({ status: 404, body: 'not found' });
        this.taskSearches.push(archived ? `${search} (archived)` : search);
        const found = atmSearch(this.body, this.archiveBody, archived, search);
        return 'views' in found
          ? route.fulfill({ status: 200, contentType: 'application/json', body: found.views })
          : route.fulfill({
              status: 400,
              contentType: 'application/json',
              body: JSON.stringify({ error: found.refused }),
            });
      }
      // ?collection=inbox: the default project's inbox items as task views (ATM-1172), its archive's with ?archived
      if (query.get('collection') === 'inbox') {
        const mine = decodeURIComponent(V1_TASKS.exec(route.request().url())![1]) === this.projectId;
        if (!mine || this.body === null) return route.fulfill({ status: 404, body: 'not found' });
        this.inboxRequests.push(route.request().url());
        const items = query.get('archived') === 'true' ? this.inboxArchive : this.inbox;
        const views = asInboxViews(this.body, inboxFile(this.body, items));
        return route.fulfill({
          status: 200,
          contentType: 'application/json',
          body: none ? withoutTasks(views) : views,
        });
      }
      // ?archived=true: the archive's tasks (T-372), as tasks-archive.json was served: counted, a 404 without one
      if (query.get('archived') === 'true') {
        const mine = decodeURIComponent(V1_TASKS.exec(route.request().url())![1]) === this.projectId;
        if (mine) this.archiveRequests++;
        return this.archiveBody === null || !mine || this.body === null
          ? route.fulfill({ status: 404, body: 'not found' })
          : route.fulfill({
              status: 200,
              contentType: 'application/json',
              body: asTaskViews(this.body, this.archiveBody, true),
            });
      }
      return answerTasks(route, V1_TASKS, (body) => {
        const views =
          body === this.body
            ? this.servedViews(asTaskViews(body, this.archiveBody, false, this.registeredBodies))
            : asTaskViews(body);
        return none ? withoutTasks(views) : views;
      });
    });
    await this.page.route(V1_STATS, (route) => {
      const url = new URL(route.request().url());
      const id = decodeURIComponent(V1_STATS.exec(url.href)![1]);
      const other = this.others.get(id);
      const body = id === this.projectId ? this.body : (other?.body ?? null);
      // A body that isn't a task file (a test of the dashboard's error handling) has no stats, as atm refuses it
      if (body === null || !isTaskFile(body))
        return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
      const archive = id === this.projectId ? this.archiveBody : null;
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: asStats(body, archive, url.searchParams),
      });
    });
    await this.page.route(V1_SYNC, (route) => {
      const id = decodeURIComponent(V1_SYNC.exec(route.request().url())![1]);
      if (id !== this.projectId && !this.others.has(id))
        return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
      return route.fulfill({ status: 200, contentType: 'application/json', body: this.syncAnswer(id) });
    });
    await this.page.route(V1_GRAPH, (route) => {
      const id = decodeURIComponent(V1_GRAPH.exec(route.request().url())![1]);
      const answer = this.graphAnswer(id);
      return answer === null
        ? route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: answer });
    });
    await this.page.route(V1_PLAN, (route) => {
      const [, id, part] = V1_PLAN.exec(route.request().url())!;
      const answer = this.planAnswer(decodeURIComponent(id), part as 'sprints' | 'releases');
      return answer === null
        ? route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: answer });
    });
    await this.page.route(V1_WORK, (route) => {
      const id = decodeURIComponent(V1_WORK.exec(route.request().url())![1]);
      const answer = this.workAnswer(id);
      return answer === null
        ? route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: answer });
    });
    await this.page.route(V1_TASK, (route) => {
      // Only a read: the task routes' changes (PATCH, comments, status) are answered where they are
      if (route.request().method() !== 'GET') return route.fallback();
      const url = new URL(route.request().url());
      const [, id, key] = V1_TASK.exec(url.href)!;
      const answer = this.taskAnswer(
        decodeURIComponent(id),
        decodeURIComponent(key),
        url.searchParams.get('collection') ?? 'tasks',
      );
      return answer === null
        ? route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "no such task"}' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: answer });
    });
    await this.page.route(V1_TALLY, (route) => {
      const url = new URL(route.request().url());
      const id = decodeURIComponent(V1_TALLY.exec(url.href)![1]);
      const answer = this.tallyAnswer(id, url.searchParams.get('collection') ?? 'tasks', url.searchParams);
      return answer === null
        ? route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: answer });
    });
    await this.page.route(V1_TIMELINE, (route) => {
      const url = new URL(route.request().url());
      const id = decodeURIComponent(V1_TIMELINE.exec(url.href)![1]);
      const body = id === this.projectId ? this.body : (this.others.get(id)?.body ?? null);
      if (body === null || !isTaskFile(body))
        return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
      this.timelineRequests.push(url.searchParams.toString());
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: asTimeline(body, id === this.projectId ? this.archiveBody : null, url.searchParams),
      });
    });
    await this.page.route(ALL_TIMELINE, (route) => {
      const url = new URL(route.request().url());
      this.timelineRequests.push(url.searchParams.toString());
      return route.fulfill({ status: 200, contentType: 'application/json', body: this.allTimeline(url.searchParams) });
    });
    const isDefault = (url: string, pattern: RegExp) => decodeURIComponent(pattern.exec(url)![1]) === this.projectId;
    await this.page.route(ARCHIVE_JSON, (route) => {
      const mine = isDefault(route.request().url(), ARCHIVE_JSON);
      if (mine) this.archiveRequests++;
      return this.archiveBody === null || !mine
        ? route.fulfill({ status: 404, body: 'not found' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: this.archiveBody });
    });
    await this.page.route(CLAIMS_JSON, (route) =>
      this.claimsBody === null || !isDefault(route.request().url(), CLAIMS_JSON)
        ? route.fulfill({ status: 404, body: 'not found' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: this.claimsBody }),
    );
    await this.page.route(WORKTREES_JSON, (route) =>
      this.worktreesBody === null || !isDefault(route.request().url(), WORKTREES_JSON)
        ? route.fulfill({ status: 404, body: 'not found' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: this.worktreesBody }),
    );
    await this.page.route(SEARCH, (route) => {
      const q = new URL(route.request().url()).searchParams.get('q') ?? '';
      this.searches.push(q);
      return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(this.search(q)) });
    });
    await this.page.route(V1_REVIEWS, (route) => {
      const url = new URL(route.request().url());
      const [, id, review] = V1_REVIEWS.exec(route.request().url())!;
      const other = this.projectReviewLists.get(decodeURIComponent(id));
      if (decodeURIComponent(id) !== this.projectId && other && !review) {
        this.reviewRequests.push(`${decodeURIComponent(id)}:${url.search}`);
        return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(other) });
      }
      if (decodeURIComponent(id) !== this.projectId)
        return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
      this.reviewRequests.push(`${review ? decodeURIComponent(review) : ''}${url.search}`);
      const refused = review ? this.reviewRefusals.get(decodeURIComponent(review)) : undefined;
      if (refused)
        return route.fulfill({
          status: refused.status,
          contentType: 'application/json',
          body: JSON.stringify({ error: refused.error }),
        });
      const round = url.searchParams.get('round');
      const ofRound = round ? this.reviewPages.get(`${decodeURIComponent(review)}?round=${round}`) : undefined;
      const found = review
        ? (ofRound ?? echoedView(this.reviewPages.get(decodeURIComponent(review)), url))
        : this.reviewList;
      return found
        ? route.fulfill({
            status: 200,
            contentType: 'application/json',
            body: JSON.stringify({ generated_at: '2026-11-17T10:00:00Z', ...(found as object) }),
          })
        : route.fulfill({
            status: 404,
            contentType: 'application/json',
            body: JSON.stringify({ error: `no review ${decodeURIComponent(review)}` }),
          });
    });
    await this.page.route(V2_ANNOTATIONS, (route) => {
      const [, id] = V2_ANNOTATIONS.exec(route.request().url())!;
      if (decodeURIComponent(id) !== this.projectId)
        return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
      const query = new URL(route.request().url()).searchParams;
      const key = `${query.get('path')}@${query.get('at') ?? ''}:${query.get('lines')}`;
      this.annotationRequests.push(key);
      const answer = this.lineAnnotations.get(key) ?? { lines: [], tasks: [], reviews: [], comments: [] };
      return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(answer) });
    });
    await this.page.route(V2_REVIEW_CHANGES, async (route) => {
      const request = route.request();
      if (!['POST', 'PATCH', 'PUT', 'DELETE'].includes(request.method())) return route.fallback();
      this.reviewChanges.push({
        method: request.method(),
        path: V2_REVIEW_CHANGES.exec(request.url())![2] ?? '',
        body: request.postDataJSON(),
        session: request.headers()['x-atm-session'],
      });
      await this.reviewChangesHeld;
      return route.fulfill({
        status: this.reviewChangeAnswer.status,
        contentType: 'application/json',
        body: JSON.stringify(this.reviewChangeAnswer.body),
      });
    });
    await this.page.route(V1_HISTORY, (route) => {
      const id = decodeURIComponent(V1_HISTORY.exec(route.request().url())![1]);
      const answer = this.historyAnswer(id);
      return answer === null
        ? route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' })
        : route.fulfill({ status: 200, contentType: 'application/json', body: answer });
    });
    await this.page.route(V1_CLASHES, (route) => {
      const id = decodeURIComponent(V1_CLASHES.exec(route.request().url())![1]);
      return route.fulfill({ status: 200, contentType: 'application/json', body: this.clashesAnswer(id) });
    });
    await this.page.route(SETTLEMENTS, (route) => {
      const request = route.request();
      if (request.method() !== 'POST') return route.fallback();
      const [status, body] = this.settle(
        request.postDataJSON() as Record<string, unknown>,
        request.headers()['x-atm-session'],
      );
      return route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
    });
    await this.page.route(TASK_EDIT, (route) => {
      const request = route.request();
      if (request.method() !== 'PATCH') return route.fallback();
      const [, id, rawKey] = TASK_EDIT.exec(request.url())!;
      const answer = (status: number, body: unknown) =>
        route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
      if (decodeURIComponent(id) !== this.projectId || this.body === null)
        return answer(404, { error: 'unknown project' });
      const key = decodeURIComponent(rawKey);
      const body = request.postDataJSON() as Record<string, unknown>;
      this.taskEdits.push({ key, body, session: request.headers()['x-atm-session'] });
      if (this.taskEditRefusal) return answer(this.taskEditRefusal.status, { error: this.taskEditRefusal.error });
      // atm's edit, played on the served tasks: each value sent, and each list's entries added and taken away
      const data = JSON.parse(this.body) as TasksData;
      const task = (data.tasks ?? []).find((t) => t.key === key || t.id === key) as Record<string, unknown> | undefined;
      if (!task) return answer(404, { error: `no task ${key}` });
      // The undo list keeps what each field the edit touches held before it
      const before = Object.fromEntries(
        Object.keys(body).map((field) => {
          const name = /^(?:add|remove)_(.+)$/.exec(field)?.[1] ?? field;
          return [name, task[name]];
        }),
      );
      const kept = this.undoList.get(key) ?? { done: [], undone: [] };
      this.undoList.set(key, { done: [...kept.done, before], undone: [] });
      for (const [field, value] of Object.entries(body)) {
        const list = /^(add|remove)_(.+)$/.exec(field);
        if (!list) {
          task[field] = value;
          continue;
        }
        const [, how, name] = list;
        const had = (task[name] as string[] | undefined) ?? [];
        const entries = value as string[];
        task[name] =
          how === 'add'
            ? [...had, ...entries.filter((e) => !had.includes(e))]
            : had.filter((e) => !entries.includes(e));
      }
      this.use(data);
      return answer(200, { generated_at: '2026-11-17T10:00:00Z', task, changed: Object.keys(body) });
    });
    // A task's revisions and its undo list (ATM-1246), and its last edit undone or made again: each field set back
    await this.page.route(V1_TASK_CHANGES, (route) => {
      const [, , rawKey] = V1_TASK_CHANGES.exec(route.request().url())!;
      const key = decodeURIComponent(rawKey);
      const list = this.undoList.get(key);
      const edit = (entries: unknown[] | undefined) => (entries?.length ? { kind: 'edit' } : null);
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({
          history: this.taskRevisions.get(key) ?? null,
          undo: edit(list?.done),
          redo: edit(list?.undone),
        }),
      });
    });
    await this.page.route(TASK_UNDO, (route) => {
      const request = route.request();
      if (request.method() !== 'POST') return route.fallback();
      const [, , rawKey, way] = TASK_UNDO.exec(request.url())!;
      const key = decodeURIComponent(rawKey);
      this.undoRequests.push({ key, way });
      const answer = (status: number, body: unknown) =>
        route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
      const list = this.undoList.get(key) ?? { done: [], undone: [] };
      const [from, to] = way === 'undo' ? [list.done, list.undone] : [list.undone, list.done];
      const entry = from.pop();
      if (!entry) return answer(404, { error: `no change of ${key} to ${way}` });
      const data = JSON.parse(this.body ?? '{}') as TasksData;
      const task = (data.tasks ?? []).find((t) => t.key === key || t.id === key) as Record<string, unknown>;
      to.push(Object.fromEntries(Object.keys(entry).map((field) => [field, task[field]])));
      for (const [field, value] of Object.entries(entry)) {
        if (value === undefined) delete task[field];
        else task[field] = value;
      }
      this.use(data);
      return answer(200, { generated_at: '2026-11-17T10:00:00Z', task, change: { kind: 'edit' } });
    });
    await this.page.route(TASK_CHANGE, (route) => {
      const request = route.request();
      const [, id, rawKey] = TASK_CHANGE.exec(request.url())!;
      const adding = request.method() === 'POST' && !rawKey;
      const moving = request.method() === 'PUT' && rawKey;
      if (!adding && !moving) return route.fallback();
      const answer = ([status, body]: [number, unknown]) =>
        route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(body) });
      if (decodeURIComponent(id) !== this.projectId) return answer([404, { error: 'unknown project' }]);
      const body = request.postDataJSON() as { collection?: string; text?: string; status?: string; reason?: string };
      const path = rawKey ? `/${rawKey}/status` : '';
      this.inboxChanges.push({ method: request.method(), path, body, session: request.headers()['x-atm-session'] });
      if (adding)
        return answer(
          body.collection === 'inbox'
            ? this.answerInbox({ add: body.text ?? '' })
            : [400, { error: 'only an inbox item is added here' }],
        );
      return answer(this.answerInbox({ move: [decodeURIComponent(rawKey), body] }));
    });
    // Asked of you (ATM-814): what other projects' inboxes ask about what this one left there
    await this.page.route(INBOX_ASKED, (route) => {
      const [, id] = INBOX_ASKED.exec(route.request().url())!;
      if (decodeURIComponent(id) !== this.projectId)
        return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ asked: this.askedOfYou }),
      });
    });
    await this.page.route(V1_DOCUMENTS, (route) => {
      const url = new URL(route.request().url());
      const path = url.searchParams.get('path') ?? '';
      const revision = url.searchParams.get('at');
      // No path: the documents' listing (ATM-766), tagged by what it answers
      if (!path && !revision) {
        const q = url.searchParams.get('q') ?? '';
        this.documentListRequests.push(q);
        if (!isDefault(route.request().url(), V1_DOCUMENTS))
          return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "unknown project"}' });
        const body = JSON.stringify(this.listedDocuments(q));
        const etag = `"l${createHash('sha1').update(body).digest('hex').slice(0, 12)}"`;
        if (route.request().headers()['if-none-match'] === etag)
          return route.fulfill({ status: 304, headers: { ETag: etag } });
        return route.fulfill({ status: 200, contentType: 'application/json', body, headers: { ETag: etag } });
      }
      if (revision) {
        this.documentRequests.push(`${path}@${revision}`);
        const doc = this.revisionDocuments.get(`${revision}:${path}`);
        return doc
          ? route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(doc) })
          : route.fulfill({
              status: 404,
              contentType: 'application/json',
              body: JSON.stringify({ error: `${path}: not a file in ${revision}` }),
            });
      }
      this.documentRequests.push(path);
      const found = isDefault(route.request().url(), V1_DOCUMENTS) ? this.documents.get(path) : undefined;
      if (!found) {
        return route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "not in the project"}' });
      }
      const etag = `"d${found.version}"`;
      if (found.status === 200 && route.request().headers()['if-none-match'] === etag) {
        this.documentsNotModified++;
        return route.fulfill({ status: 304, headers: { ETag: etag } });
      }
      return route.fulfill({
        status: found.status,
        contentType: 'application/json',
        body: JSON.stringify(found.body),
        headers: found.status === 200 ? { ETag: etag } : undefined,
      });
    });
    await this.page.route(V1_FILES, (route) => {
      const query = new URL(route.request().url()).searchParams;
      const path = query.get('path') ?? '';
      const at = query.get('at');
      this.fileRequests.push(at ? `${path}@${at}` : path);
      const image = isDefault(route.request().url(), V1_FILES)
        ? this.images.get(at ? `${at}:${path}` : path)
        : undefined;
      return image
        ? route.fulfill({ status: 200, contentType: image.contentType, body: image.body })
        : route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "not in the project"}' });
    });
    await this.page.route(LOGO, (route) => {
      const svg = this.logos.get(decodeURIComponent(LOGO.exec(route.request().url())![1]));
      return svg
        ? route.fulfill({ status: 200, contentType: 'image/svg+xml', body: svg })
        : route.fulfill({ status: 404, contentType: 'application/json', body: '{"error": "no logo"}' });
    });
  }

  /** api/search's answer (docs/multi-project-api.md 2.4): per project, the IDs of the tasks in which every word of
   * `q` appears in the ID, name, description, type, labels or notes, or the project's name */
  private search(q: string): Record<string, string[]> {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return {};
    const projects = [
      { id: this.projectId, name: String(this.meta.project ?? this.projectId), body: this.body ?? '{"tasks":[]}' },
      ...[...this.others].map(([id, p]) => ({ id, name: p.name, body: p.body })),
    ];
    const found: Record<string, string[]> = {};
    for (const p of projects) {
      const ids = (JSON.parse(p.body) as TasksData).tasks
        .filter((t) => {
          const notes = Array.isArray(t.notes) ? t.notes.map((n) => (n as { text?: string }).text) : [];
          const text = [p.name, t.id, t.name, t.description, t.type, ...((t.labels as string[]) ?? []), ...notes]
            .join(' ')
            .toLowerCase();
          return words.every((w) => text.includes(w));
        })
        .map((t) => String(t.id));
      if (ids.length) found[p.id] = ids;
    }
    return found;
  }

  /** Give a project a logo, an SVG served at p/<id>/logo; null lists a logo that fails to load (a 404) */
  logo(id: string, svg: string | null) {
    this.logos.set(id, svg);
    return this;
  }

  /** Serve worktrees.json (the project's git worktrees, main first, linked ones with their differing tasks); null
   * makes it a 404 (no linked worktrees) again. */
  worktrees(worktrees: Record<string, unknown>[] | null) {
    this.worktreesBody =
      worktrees === null ? null : JSON.stringify({ generated_at: '2026-01-01T00:00:00Z', worktrees });
    return this;
  }

  /** The paths of requests the page made to the server's routes (api/, p/), when it plays the app (asApp) */
  httpRequests: string[] = [];
  /** The address of the deep link the app was started with (link), and the page's channel for later ones */
  private startLink: string | null = null;
  private linkChannel: number | null = null;
  private linkMessages = 0;

  /** The app was started by a deep link: its address, as the app makes it from `atm://…` (T-459) */
  link(address: string) {
    this.startLink = address;
    return this;
  }

  /** A deep link while the app runs: its address on the page's channel */
  async pushLink(address: string) {
    if (this.linkChannel === null) throw new Error('the page has not subscribed to links');
    const index = this.linkMessages++;
    await this.page.evaluate(
      ([id, message, at]) => {
        const callbacks = (window as unknown as { __atmCallbacks: Record<number, (m: unknown) => void> })
          .__atmCallbacks;
        callbacks[id as number]({ index: at, message });
      },
      [this.linkChannel, address, index] as const,
    );
  }

  /** The page's menu channel (T-512), and what it last reported the menu shows */
  private menuChannel: number | null = null;
  private menuMessages = 0;
  menuState: Record<string, unknown> | null = null;

  /** A menu item chosen: its action on the page's menu channel, as the app sends it */
  async chooseMenu(action: { kind: string; id?: string }) {
    if (this.menuChannel === null) throw new Error('the page has not subscribed to the menu');
    const index = this.menuMessages++;
    await this.page.evaluate(
      ([id, message, at]) => {
        const callbacks = (window as unknown as { __atmCallbacks: Record<number, (m: unknown) => void> })
          .__atmCallbacks;
        callbacks[id as number]({ index: at, message });
      },
      [this.menuChannel, action, index] as const,
    );
  }

  /** Each workspace's pinned tabs as the app shares them between its windows (ATM-842: `pinned_tabs`,
   * `set_pinned_tabs`), and the page's channel for another window's change */
  pins: Record<string, string[]> = {};
  private pinChannel: number | null = null;
  private pinMessages = 0;

  /** Another window changed `workspace`'s pinned tabs: its message on the page's channel, as the app sends it */
  async pinsChangedElsewhere(workspace: string, addresses: string[]) {
    if (this.pinChannel === null) throw new Error('the page has not subscribed to the pinned tabs');
    if (addresses.length) this.pins[workspace] = addresses;
    else delete this.pins[workspace];
    const index = this.pinMessages++;
    await this.page.evaluate(
      ([id, message, at]) => {
        const callbacks = (window as unknown as { __atmCallbacks: Record<number, (m: unknown) => void> })
          .__atmCallbacks;
        callbacks[id as number]({ index: at, message });
      },
      [this.pinChannel, { workspace, addresses }, index] as const,
    );
  }

  /** The page's live change subscriptions (T-506), by ID: what each watches and its channel */
  subscriptions = new Map<number, { workspace: string; project: string | null; channel: number }>();
  private nextSubscription = 0;
  private changeMessages = new Map<number, number>();

  /** Something changed in what the page watches: a message on each subscription's channel that matches (the
   * workspace's, or `project`'s), as the app's watcher sends it */
  async pushChange(project: string | null = null) {
    const targets = [...this.subscriptions.values()].filter((s) => s.project === project);
    if (targets.length === 0) throw new Error(`the page has not subscribed to ${project ?? 'its workspace'}`);
    for (const s of targets) {
      const index = this.changeMessages.get(s.channel) ?? 0;
      this.changeMessages.set(s.channel, index + 1);
      await this.page.evaluate(
        ([id, message, at]) => {
          const callbacks = (window as unknown as { __atmCallbacks: Record<number, (m: unknown) => void> })
            .__atmCallbacks;
          callbacks[id as number]({ index: at, message });
        },
        [s.channel, { workspace: s.workspace, project: s.project }, index] as const,
      );
    }
  }

  /** The update the app's `check_update` finds (T-483; none: up to date), and why `check_update` (ATM-908) and
   * `install_update` fail, if they should */
  update: { version: string; current_version: string; notes: string | null } | null = null;
  updateCheckFails: string | null = null;
  updateFails: string | null = null;
  /** What `install_update` sends on its progress channel before it returns (T-526) */
  updateProgress: unknown[] = [];
  /** `install_update` returns once this settles: a test holds it to look at the download's progress */
  updateInstallHeld: Promise<unknown> = Promise.resolve();
  /** The update commands the page called, in order */
  updateCalls: string[] = [];
  /** `list_projects` answers once this settles: a test holds it to look at the page before atm has listed the
   * projects (ATM-776) */
  listProjectsHeld: Promise<unknown> = Promise.resolve();

  /** The app's agent commands the page called, in order (`agents_status`, `connect_agents <harness>`) */
  agentCalls: string[] = [];
  /** The titles the page gave its window (`set_title`, T-511), in order */
  windowTitles: string[] = [];
  /** What the window has of the platform's own (`shell`): macOS's by default; Linux's has none of it, Windows' its
   * title bar (`system_title_bar`, ATM-1026) */
  windowShell = { system_menu_bar: true, system_window_buttons: true, system_title_bar: false };
  /** The window commands the page called (T-513), in order */
  windowCalls: string[] = [];
  /** The addresses the page opened a new window at (`open_window`), in order */
  openedWindows: string[] = [];
  /** How many times the page asked the app for a project's tasks (`project_tasks`) */
  projectTaskRequests = 0;
  /** The tabs the window comes back with as the app starts (`restored_tabs`, T-518), answered once */
  restoredTabs: KeptTabs | null = null;
  /** The tabs the page last kept for the next start (`save_tabs`) */
  savedTabs: KeptTabs | null = null;
  /** What the page told the app about what needs you (`needs_you`, T-518, T-520), in order: the workspace it shows,
   * and whether the badge and the notifications are on (the app reads the counts itself) */
  needsYouCalls: { workspace: string; choice: Record<string, boolean>; badge: boolean; notify: boolean }[] = [];
  /** The external links the page asked the app to open in the user's browser (`open_url`, T-551), in order */
  openedUrls: string[] = [];
  /** The harnesses that have atm's skills (connect_agents adds one) */
  private agentsConnected = new Set<string>();

  /** The harnesses' status, as `agents_status` reports it: Claude Code's folder, and the one Codex and Cursor (found
   * here) share with others, Cursor listing atm's skills twice once both have them (T-413) */
  private harnessStatus() {
    const harness = (id: string, label: string, folder: string, tools: [string, string, boolean][]) => ({
      harness: id,
      label,
      detected: true,
      scope: 'user',
      folder,
      version: '0.0.0',
      skills: AGENT_SKILLS.map((skill) => ({
        skill,
        path: `${folder}/${skill}`,
        state: this.agentsConnected.has(id) ? 'linked' : 'missing',
        version: null,
      })),
      tools: tools.map(([tool, label, detected]) => ({ tool, label, detected })),
      duplicates: id === 'agents' && this.agentsConnected.size === 2 ? ['Cursor'] : [],
    });
    return [
      harness('claude', 'Claude Code', '/Users/me/.claude/skills', [['claude', 'Claude Code', true]]),
      harness('agents', 'Codex, Copilot, Cursor, OpenCode and Gemini CLI', '/Users/me/.agents/skills', [
        ['codex', 'Codex', true],
        ['copilot', 'Copilot CLI', false],
        ['cursor', 'Cursor', true],
      ]),
    ];
  }

  /**
   * Play the atm app instead of atm serve (T-457): the page runs as in Tauri's window (`isTauri`, Tauri's IPC
   * internals mocked, as `@tauri-apps/api/mocks` does), and the app's commands answer from the same data as the routes
   * (the default workspace's projects, their tasks as atm's views, claims, worktrees, search, logos). Requests the page
   * still makes to the server's routes are recorded in `httpRequests`: the app has none to answer them.
   *
   * `layout` (ATM-804): the layout chosen in Settings unless the page has one kept already. Project-focused by
   * default, the layout with the tab strip most of the app's specs are about; `tab` for the tab-focused sidebar's
   * (ATM-807); `null` for none chosen (the default's: project-focused).
   */
  /** The page as the atm app shows it. `upgraded` (the default): the specs' workspaces have had their tabs from an
   * earlier version turned into their Projects rows already (ATM-961), so the tab the app starts on stays a tab; false
   * plays the first start after the update */
  async asApp({ upgraded = true }: { upgraded?: boolean } = {}) {
    if (upgraded) {
      await this.page.addInitScript((workspaces) => {
        try {
          const kept = JSON.parse(localStorage.getItem('atm-dashboard') ?? '{}') as Record<string, unknown>;
          if (!('rowsUpgraded' in kept))
            localStorage.setItem('atm-dashboard', JSON.stringify({ ...kept, rowsUpgraded: workspaces }));
        } catch {
          // No storage: every start is the first
        }
      }, UPGRADED_WORKSPACES);
    }
    this.page.on('request', (r) => {
      // A new page: its channels are its own, numbered from the start (ATM-1039)
      if (r.isNavigationRequest() && r.frame() === this.page.mainFrame()) {
        this.machineChannels.clear();
        this.channelIndex.clear();
      }
      const { pathname } = new URL(r.url());
      if (/^\/(api|p)\//.test(pathname)) this.httpRequests.push(pathname);
    });
    await this.page.exposeFunction('__atmInvoke', async (command: string, args: Record<string, unknown>) => {
      // As the page asks, before any answer is held
      this.commands.push({ command, project: typeof args.project === 'string' ? args.project : null });
      if (command === 'install_update') return this.answerInstall(args);
      if (command === 'add_machine') return this.answerAddMachine(args);
      if (command === 'subscribe_machine') return this.answerSubscribeMachine(args);
      if (command === 'retry_machine') return this.answerRetryMachine(args);
      if (command === 'list_projects') await this.listProjectsHeld;
      return this.reload(command, args);
    });
    await this.page.addInitScript((version) => {
      const w = window as unknown as Record<string, unknown> & {
        __atmInvoke: (command: string, args: unknown) => Promise<{ ok?: unknown; error?: unknown }>;
      };
      w.isTauri = true;
      // The callbacks Tauri's IPC calls back (a channel's messages), by ID, so a test can send on a channel
      const callbacks: Record<number, (message: unknown) => void> = {};
      w.__atmCallbacks = callbacks;
      let next = 0;
      w.__TAURI_INTERNALS__ = {
        invoke: (command: string, args: unknown) =>
          w.__atmInvoke(command, args ?? {}).then((r) => ('error' in r ? Promise.reject(r.error) : r.ok)),
        transformCallback: (callback: (message: unknown) => void) => {
          next += 1;
          callbacks[next] = callback;
          return next;
        },
        unregisterCallback: () => {},
        // The app's asset scheme (`atm:`, ADR-005) is this test server, which serves CompMD's build with atm serve's
        // headers (serve.mjs); any other scheme as Tauri writes it on macOS
        convertFileSrc: (path: string, protocol = 'asset') =>
          protocol === 'atm'
            ? `${location.origin}/${encodeURIComponent(path)}`
            : `${protocol}://localhost/${encodeURIComponent(path)}`,
        metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
      };
      // What CompMD's plugin gives the page, the bundle's origin (ADR-006): here the test server's, which serves the
      // same bundle as atm serve, as the plugin serves it on compmd:
      w.__COMPMD__ = { origin: `${location.origin}/assets/compmd/${version}/compmd/` };
    }, compmdVersion());
    return this;
  }

  /** What `machine_suggestions` answers (ATM-1037) */
  machineSuggestions: { host: string; source: string }[] = [];
  /** How each `add_machine` goes, in order: the notices it sends on the page's channel, then, once `held` settles,
   * its answer (`ok`) or its error's message (`error`) */
  addMachineScripts: {
    notices: { state: Record<string, unknown>; words: string | null }[];
    held?: Promise<unknown>;
    ok?: Record<string, unknown>;
    error?: string;
  }[] = [];
  /** The machines `list_machines` answers (ATM-1038) */
  machines: { id: string; name: string; host: string; user?: string; port?: number; route?: string }[] = [];
  /** What atm on a machine answers to whoami through `remote_request` (ATM-1042), the change API this page's (ATM-1196) */
  machineWhoami: Record<string, unknown> = {
    atm: true,
    version: '0.50.0',
    os: 'linux',
    arch: 'aarch64',
    api: API_VERSION,
  };
  /** What `machine_projects` answers, by machine ID: its workspaces with their projects */
  machineCatalogs: Record<string, { workspaces: unknown[] }> = {};
  /** The machine commands the page called, with their arguments (the channel left out) */
  machineCalls: { command: string; args: Record<string, unknown> }[] = [];

  private async answerAddMachine(args: Record<string, unknown>): Promise<{ ok?: unknown; error?: unknown }> {
    const { channel, ...rest } = args;
    this.machineCalls.push({ command: 'add_machine', args: rest });
    const script = this.addMachineScripts.shift();
    if (!script) return { error: { kind: 'failed', message: 'no script for this add_machine' } };
    const id = channelId(channel);
    for (const [index, message] of script.notices.entries()) {
      await this.page.evaluate(
        ([id, message, at]) => {
          const callbacks = (window as unknown as { __atmCallbacks: Record<number, (m: unknown) => void> })
            .__atmCallbacks;
          callbacks[id as number]({ index: at, message });
        },
        [id, message, index] as const,
      );
    }
    await script.held;
    return script.error ? { error: { kind: 'failed', message: script.error } } : { ok: script.ok };
  }

  /** Each machine's workspaces as atm there answers them through `remote_request` (ATM-1039): their projects, each
   * with its task file */
  private remoteMachines: Record<string, Record<string, { id: string; name: string; path: string; body: string }[]>> =
    {};

  /** Machine `machine`'s workspace `workspace` holds these projects (a fixture by name or inline tasks each) */
  remoteWorkspace(
    machine: string,
    workspace: string,
    projects: { id: string; name: string; path: string; data: string | TasksData }[],
  ) {
    this.remoteMachines[machine] = {
      ...this.remoteMachines[machine],
      [workspace]: projects.map(({ data, ...p }) => ({ ...p, body: toBody(data) })),
    };
    return this;
  }
  /** Each machine's connection, as `subscribe_machine` tells it (connected unless set) */
  machineStates: Record<string, { state: Record<string, unknown>; words: string | null }> = {};
  /** The requests the page sent through `remote_request`, as `<machine> <method> <path>` */
  remoteRequests: string[] = [];
  /** The pages' machine watches: each machine's channels */
  private machineChannels = new Map<string, number[]>();
  /** The next index of each channel's message, as Tauri's channels number them */
  private channelIndex = new Map<number, number>();

  /** A message on the page's channel `id`, numbered after the last */
  private async sendOn(id: number, message: unknown) {
    const at = this.channelIndex.get(id) ?? 0;
    this.channelIndex.set(id, at + 1);
    await this.page.evaluate(
      ([id, message, at]) => {
        const callbacks = (window as unknown as { __atmCallbacks: Record<number, (m: unknown) => void> })
          .__atmCallbacks;
        callbacks[id as number]?.({ index: at, message });
      },
      [id, message, at] as const,
    );
  }

  /** Machine `machine`'s connection is now `state`, told to the pages watching it */
  async tellMachine(machine: string, state: Record<string, unknown>, words: string | null) {
    this.machineStates[machine] = { state, words };
    for (const id of this.machineChannels.get(machine) ?? []) await this.sendOn(id, { machine, state, words });
  }

  private async answerSubscribeMachine(args: Record<string, unknown>): Promise<{ ok?: unknown; error?: unknown }> {
    const machine = String(args.machine);
    const id = channelId(args.channel);
    this.machineCalls.push({ command: 'subscribe_machine', args: { machine } });
    this.machineChannels.set(machine, [...(this.machineChannels.get(machine) ?? []), id]);
    const now = this.machineStates[machine] ?? { state: { kind: 'connected' }, words: null };
    await this.sendOn(id, { machine, ...now });
    return { ok: ++this.nextSubscription };
  }

  /** *Retry now*: the machine connected again */
  private async answerRetryMachine(args: Record<string, unknown>): Promise<{ ok?: unknown; error?: unknown }> {
    const machine = String(args.machine);
    this.machineCalls.push({ command: 'retry_machine', args: { machine } });
    this.machineChannels.delete(machine);
    this.machineStates[machine] = { state: { kind: 'connected' }, words: null };
    return { ok: null };
  }

  /** `remote_request`: atm on the machine's answer, from `remoteMachines`; a machine not connected fails it */
  private remoteAnswer(args: Record<string, unknown>): { ok?: unknown; error?: unknown } {
    const machine = String(args.machine);
    const request = args.request as { method: string; path: string; body: number[] };
    this.remoteRequests.push(`${machine} ${request.method} ${request.path}`);
    const state = this.machineStates[machine]?.state.kind ?? 'connected';
    if (state !== 'connected') return { error: { kind: 'failed', message: `${machine} isn’t connected` } };
    const answer = (status: number, body: unknown) => ({
      ok: {
        status,
        headers: [['content-type', 'application/json']],
        body: [...Buffer.from(JSON.stringify(body))],
      },
    });
    if (request.path === '__atm/whoami') return answer(200, this.machineWhoami);
    // A workspace's search and All projects' timeline there (ATM-1041), over its projects
    const [whole, wholeWorkspace, across] =
      /^api\/v2\/workspaces\/([^/]+)\/(search|timeline)$/.exec(request.path.split('?')[0]) ?? [];
    if (whole) {
      const listed = this.remoteMachines[machine]?.[decodeURIComponent(wholeWorkspace)];
      if (!listed) return answer(404, { error: 'not found' });
      const query = new URLSearchParams(request.path.split('?')[1] ?? '');
      if (across === 'search') {
        const words = (query.get('q') ?? '').toLowerCase().split(/\s+/).filter(Boolean);
        return answer(
          200,
          Object.fromEntries(
            listed.map((p) => [
              p.id,
              (JSON.parse(p.body) as TasksData).tasks
                .filter((t) => words.every((w) => `${t.id} ${t.name}`.toLowerCase().includes(w)))
                .map((t) => t.id),
            ]),
          ),
        );
      }
      return answer(200, {
        from: query.get('from'),
        to: query.get('to'),
        projects: listed.map((p) => {
          const { sprints, releases } = JSON.parse(asTimeline(p.body, null, query)) as Record<string, unknown>;
          return { id: p.id, name: p.name, sprints, releases };
        }),
      });
    }
    const [, workspace, rest] = /^api\/v2\/workspaces\/([^/]+)\/projects(.*)$/.exec(request.path.split('?')[0]) ?? [];
    const projects = workspace ? this.remoteMachines[machine]?.[decodeURIComponent(workspace)] : undefined;
    if (!projects) return answer(404, { error: 'not found' });
    // With each one's summary, as atm serve lists them (its Omniboard cards: ATM-1041)
    if (!rest)
      return answer(200, {
        projects: projects.map(({ id, name, path, body }) => ({ id, name, path, summary: atmSummary(body) })),
      });
    const [, id, route] = /^\/([^/]+)\/(.+)$/.exec(rest) ?? [];
    const project = projects.find((p) => p.id === decodeURIComponent(id ?? ''));
    if (!project) return answer(404, { error: 'unknown project' });
    // Its reviews (ATM-1051): the pages and answers this machine's are served from, its changes recorded the same way
    const [inReviews, review] = /^reviews(?:\/([^/]+))?/.exec(route) ?? [];
    if (inReviews) {
      if (request.method !== 'GET') {
        const text = Buffer.from(request.body ?? []).toString();
        this.reviewChanges.push({
          method: request.method,
          path: route.slice('reviews'.length),
          body: text ? (JSON.parse(text) as unknown) : null,
          session: undefined,
          machine,
        });
        return answer(this.reviewChangeAnswer.status, this.reviewChangeAnswer.body);
      }
      const found = review ? this.reviewPages.get(decodeURIComponent(review)) : this.reviewList;
      return found
        ? answer(200, { generated_at: '2026-11-17T10:00:00Z', ...(found as object) })
        : answer(404, { error: `no review ${review}` });
    }
    const query = new URLSearchParams(request.path.split('?')[1] ?? '');
    if (route === 'tasks') {
      // A page of a List or board query (ATM-1241), as the route answers it; without one, every view
      const parsed = JSON.parse(
        query.has('limit') ? asListPage(asTaskViews(project.body), query, null) : asTaskViews(project.body),
      ) as Record<string, unknown>;
      delete parsed.generated_at;
      return answer(200, parsed);
    }
    // Its tally with the filters' facets (ATM-1221, ATM-1234), of the same views
    if (route === 'tally') return answer(200, JSON.parse(asTally(asTaskViews(project.body), null, query)));
    // Its sprints and releases (ATM-1256), of the same views
    if (route === 'sprints' || route === 'releases')
      return answer(200, JSON.parse(asPlan(asTaskViews(project.body), route)));
    if (route === 'timeline') {
      const parsed = JSON.parse(asTimeline(project.body, null, new URLSearchParams(request.path.split('?')[1] ?? '')));
      delete parsed.generated_at;
      return answer(200, parsed);
    }
    if (route === 'claims') return answer(200, { claims: [] });
    if (route === 'worktrees') return answer(200, { worktrees: [] });
    return answer(404, { error: 'not found' });
  }

  /** `install_update` (T-526): its progress on the page's channel (`updateProgress`, in order), then, once
   * `updateInstallHeld` lets it go, installed (true), or why it failed (`updateFails`) */
  private async answerInstall(args: Record<string, unknown>): Promise<{ ok?: unknown; error?: unknown }> {
    this.updateCalls.push('install_update');
    if (this.updateFails) return { error: { kind: 'failed', message: this.updateFails } };
    const channel = channelId(args.progress);
    for (const [index, message] of this.updateProgress.entries()) {
      await this.page.evaluate(
        ([id, message, at]) => {
          const callbacks = (window as unknown as { __atmCallbacks: Record<number, (m: unknown) => void> })
            .__atmCallbacks;
          callbacks[id as number]({ index: at, message });
        },
        [channel, message, index] as const,
      );
    }
    await this.updateInstallHeld;
    return { ok: true };
  }

  /** Where the default project's code reviews stand, by review ID (ATM-621): what atm reads from its reviews folder
   * into each task's `derived.review_statuses`, and into the status of the review it waits on (`derived.review`,
   * ATM-717). The fixture's views come from atm run outside git, with no reviews folder, so atm names the review
   * without a status and a test sets them here; atm's own reading and choice are tested by atm-lib and the CLI suite */
  reviewStatuses: Record<string, string> = {};

  /** The default project answers as one on sidedb (ATM-1216): its snapshot says it keeps no archive, as atm's does
   * for a sidedb store (atm-lib's snapshot tests and serve.test.mjs check atm's side) */
  private sidedb = false;

  /** Answer for the default project as atm does for one on sidedb: no archive kept, whatever its meta says. Its
   * worktrees are set with `worktrees`, every copy without tasks of its own, as on sidedb they are the one database */
  onSidedb() {
    this.sidedb = true;
    return this;
  }

  /** How the default project's syncing has gone, as its sync route answers (ATM-1215): none, as for files, unless a
   * test sets one with `syncing` (atm's own status is tested by atm-db, atm-lib and serve.test.mjs) */
  private syncStatus: SyncStatus | null = null;

  /** Answer the default project's sync route with `status` from now on (its next load reads it) */
  syncing(status: SyncStatus | null) {
    this.syncStatus = status;
    return this;
  }

  /** The default project's clashes, as its clashes route answers (ATM-1233): none, as for files, unless a test sets
   * some with `clashing` (atm's own are tested by atm-db, atm-lib and serve.test.mjs) */
  private clashList: FieldClash[] = [];
  /** Each settlement the page sent, its body and session token */
  settlements: { body: Record<string, unknown>; session: string | undefined }[] = [];
  /** The clashes as they are once someone settled meanwhile: the next settlement is refused (409) and they are these */
  settledMeanwhile: FieldClash[] | null = null;

  /** Answer the default project's clashes route with `clashes` from now on */
  clashing(clashes: FieldClash[]) {
    this.clashList = clashes;
    return this;
  }

  /** The clashes route's answer for `project`: the default project's, none for another */
  private clashesAnswer(project: string): string {
    return JSON.stringify({ clashes: project === this.projectId ? this.clashList : [] });
  }

  /** A settlement as atm answers it: the clash gone and the clashes left, or refused as atm refuses it */
  private settle(body: Record<string, unknown>, session: string | undefined): [number, unknown] {
    this.settlements.push({ body, session });
    if (this.settledMeanwhile) {
      this.clashList = this.settledMeanwhile;
      this.settledMeanwhile = null;
      return [409, { error: `the clash ${String(body.clash)} changed or was settled since: look at it again` }];
    }
    if (!this.clashList.some((c) => c.id === body.clash)) return [409, { error: 'settled already' }];
    this.clashList = this.clashList.filter((c) => c.id !== body.clash);
    return [200, { clashes: this.clashList }];
  }

  /** The graph route's answer for `project` (ATM-1224): of the views the tasks route serves, and the archive's; null
   * for a project or body atm refuses */
  private graphAnswer(project: string, as: typeof asGraph = asGraph): string | null {
    const mine = project === this.projectId;
    const body = mine ? this.body : (this.others.get(project)?.body ?? null);
    if (body === null || !isTaskFile(body)) return null;
    const working = mine
      ? this.servedViews(asTaskViews(body, this.archiveBody, false, this.registeredBodies))
      : asTaskViews(body);
    const archived = mine ? this.archivedViews(body) : null;
    return as(working, archived);
  }

  /** How many times the page asked for the default project's sprints and releases (ATM-1256) */
  planRequests = 0;

  /** The sprints or the releases route's answer for `project` (ATM-1256): of the same views as the graph's */
  private planAnswer(project: string, part: 'sprints' | 'releases'): string | null {
    if (project === this.projectId) this.planRequests++;
    return this.graphAnswer(project, (working) => asPlan(working ?? '{}', part));
  }

  /** The work route's answer for `project` (ATM-1231): of the same views as the graph's */
  private workAnswer(project: string): string | null {
    return this.graphAnswer(project, asWork);
  }

  /** How many times the page asked for the default project's history (ATM-1232) */
  historyRequests = 0;

  /** The history route's answer for `project` (ATM-1232): of the same views as the graph's */
  private historyAnswer(project: string): string | null {
    if (project === this.projectId) this.historyRequests++;
    return this.graphAnswer(project, asHistory);
  }

  /** The one-task route's answer for `key` in `project`'s `collection` (ATM-1222): of the views the tasks route serves,
   * and the archive's; null for a key of no task, or a project or body atm refuses */
  private taskAnswer(project: string, key: string, collection: string): string | null {
    const mine = project === this.projectId;
    const body = mine ? this.body : (this.others.get(project)?.body ?? null);
    if (body === null || !isTaskFile(body)) return null;
    if (collection === 'inbox')
      return mine
        ? asTaskDetail(
            asInboxViews(body, inboxFile(body, this.inbox)),
            asInboxViews(body, inboxFile(body, this.inboxArchive)),
            key,
          )
        : null;
    const working = mine
      ? this.servedViews(asTaskViews(body, this.archiveBody, false, this.registeredBodies))
      : asTaskViews(body);
    const archived = mine ? this.archivedViews(body) : null;
    return asTaskDetail(working, archived, key, body);
  }

  /** The tally route's answer for `project`'s `collection` (ATM-1221): of the views the tasks route serves, and the
   * archive's; null for a project or body atm refuses, as the tasks route */
  private tallyAnswer(
    project: string,
    collection: string,
    query: URLSearchParams = new URLSearchParams(),
  ): string | null {
    const mine = project === this.projectId;
    const body = mine ? this.body : (this.others.get(project)?.body ?? null);
    if (body === null || !isTaskFile(body)) return null;
    if (collection === 'inbox')
      return mine
        ? asTally(
            asInboxViews(body, inboxFile(body, this.inbox)),
            asInboxViews(body, inboxFile(body, this.inboxArchive)),
          )
        : null;
    const working = mine
      ? this.servedViews(asTaskViews(body, this.archiveBody, false, this.registeredBodies))
      : asTaskViews(body);
    const archived = mine ? this.archivedViews(body) : null;
    const search = query.get('search');
    const found = search
      ? { working: this.searchFound(body, false, search), archived: this.searchFound(body, true, search) }
      : undefined;
    return asTally(working, archived, query, found);
  }

  /** The IDs atm's search finds among the default project's working tasks or its archive's (ATM-1214); none for a text
   * that isn't a search */
  private searchFound(body: string, archived: boolean, text: string): ReadonlySet<string> {
    if (archived && this.archiveBody === null) return new Set();
    const found = atmSearch(body, this.archiveBody, archived, text);
    return new Set('views' in found ? viewsIn(found.views).map((v) => String(v.task.id)) : []);
  }

  /** The tasks route's answer to the List's query (ATM-1235: a page of a group), as atm answers it: what its groups and
   * its search keep, its page, its total and its kinds; a text that isn't a search is atm's refusal. Counted, as the
   * pages the List asks for, in `listRequests` */
  private listAnswer(project: string, query: URLSearchParams): { status: number; body: string } {
    const mine = project === this.projectId;
    const body = mine ? this.body : (this.others.get(project)?.body ?? null);
    const archived = query.get('archived') === 'true';
    // The inbox's items (ATM-1240), the default project's, its archive's with `archived`
    if (query.get('collection') === 'inbox') {
      if (!mine || body === null) return { status: 404, body: '{"error": "not found"}' };
      this.listRequests.push(query.toString());
      const items = asInboxViews(body, inboxFile(body, archived ? this.inboxArchive : this.inbox));
      return { status: 200, body: asListPage(items, query, null) };
    }
    if (body === null || (archived && (!mine || this.archiveBody === null)))
      return { status: 404, body: '{"error": "not found"}' };
    if (mine) this.listRequests.push(query.toString());
    const views = archived
      ? asTaskViews(body, this.archiveBody, true)
      : mine
        ? this.servedViews(asTaskViews(body, this.archiveBody, false, this.registeredBodies))
        : asTaskViews(body);
    const search = query.get('search');
    if (search) {
      const found = atmSearch(body, this.archiveBody, archived, search);
      if ('refused' in found) return { status: 400, body: JSON.stringify({ error: found.refused }) };
      return {
        status: 200,
        body: asListPage(views, query, new Set(viewsIn(found.views).map((v) => String(v.task.id)))),
      };
    }
    return { status: 200, body: asListPage(views, query, null) };
  }

  /** The List's page queries (ATM-1235) the default project's tasks route was asked, in order */
  listRequests: string[] = [];

  /** The default project's archive's views (as text), for the answers that hold them apart (the tally, the graph, a
   * task's details); none without an archive, and none on sidedb, which keeps none (ATM-1216) */
  private archivedViews(body: string): string | null {
    return this.archiveBody !== null && !this.sidedb ? asTaskViews(body, this.archiveBody, true) : null;
  }

  /** The sync route's answer for `project`: the default project's status, none for another */
  private syncAnswer(project: string): string {
    return JSON.stringify({ sync: project === this.projectId ? this.syncStatus : null });
  }

  /** The default project's task views (as text) as atm serves them: with the statuses of the reviews each task links,
   * and on sidedb with no archive kept */
  private servedViews(text: string): string {
    const reviewed = this.withWorktreeCopies(this.withCommitLocations(this.withReviewStatuses(text)));
    if (!this.sidedb) return reviewed;
    return JSON.stringify({ ...(JSON.parse(reviewed) as Record<string, unknown>), archive: 'not_needed' });
  }

  /** Where the default project's tasks' work is, by task ID (ATM-1217): what atm reads from git's refs into each
   * task's `derived.commit_location`. The fixture's views come from atm run outside git, so a test sets them here;
   * atm's own reading is tested by atm-lib's `commit_location` tests and the CLI suite */
  commitLocations: Record<string, CommitLocation> = {};

  /** Task views (as text) with where each task's work is, as atm serves them */
  private withCommitLocations(text: string): string {
    if (!Object.keys(this.commitLocations).length) return text;
    const parsed = JSON.parse(text) as { tasks?: { task: { id?: string }; derived: Record<string, unknown> }[] };
    for (const view of parsed.tasks ?? []) {
      const location = view.task.id ? this.commitLocations[view.task.id] : undefined;
      if (location) view.derived = { ...view.derived, commit_location: location };
    }
    return JSON.stringify(parsed);
  }

  /** Task views (as text) with each task from the worktree where it got furthest, as atm serves them (ATM-1242): a
   * linked worktree's shown copies in place of the main one's, those only there after them, each with the branch (or
   * path) it is from in `derived.from_worktree` */
  private withWorktreeCopies(text: string): string {
    type View = { task: { id?: string }; derived: Record<string, unknown> };
    type LinkedWorktree = { path: string; branch?: string | null; main: boolean; tasks?: View[]; shown?: string[] };
    const worktrees = this.worktreesBody
      ? (JSON.parse(this.worktreesBody) as { worktrees: LinkedWorktree[] }).worktrees.filter((w) => !w.main)
      : [];
    if (!worktrees.length) return text;
    const parsed = JSON.parse(text) as { tasks?: View[] };
    const views = parsed.tasks ?? [];
    for (const tree of worktrees) {
      const fromHere = new Set(tree.shown ?? []);
      for (const copy of tree.tasks ?? []) {
        if (!copy.task.id || !fromHere.has(copy.task.id)) continue;
        const shown = { ...copy, derived: { ...copy.derived, from_worktree: tree.branch ?? tree.path } };
        const at = views.findIndex((v) => v.task.id === copy.task.id);
        if (at === -1) views.push(shown);
        else views[at] = shown;
      }
    }
    return JSON.stringify({ ...parsed, tasks: views });
  }

  /** Task views (as text) with the statuses of the reviews each task links, as atm serves them */
  private withReviewStatuses(text: string): string {
    if (!Object.keys(this.reviewStatuses).length) return text;
    const parsed = JSON.parse(text) as {
      tasks?: { task: Record<string, unknown>; derived: Record<string, unknown> }[];
    };
    for (const view of parsed.tasks ?? []) {
      const links = (view.task.code_reviews ?? []) as { id: string }[];
      const known = Object.fromEntries(
        links.filter((l) => l.id in this.reviewStatuses).map((l) => [l.id, this.reviewStatuses[l.id]]),
      );
      if (!Object.keys(known).length) continue;
      const review = view.derived.review as { id: string } | undefined;
      view.derived = {
        ...view.derived,
        review_statuses: known,
        ...(review && review.id in known ? { review: { ...review, status: known[review.id] } } : {}),
      };
    }
    return JSON.stringify(parsed);
  }

  /** The reload commands' answers (ATM-768), in order: the command, and whether it carried a body (the page didn't
   * have it) */
  reloads: { command: string; body: boolean }[] = [];
  /** Every command the page called, in order, with the project it named (ATM-776) */
  commands: { command: string; project: string | null }[] = [];

  /** A command's answer, a reload command's as the app's `ReloadAnswer` (ATM-768): its tag (a hash of the answer and what
   * asked for it) and its body, or none when the page's `known` tag is still it */
  private reload(command: string, args: Record<string, unknown>): { ok?: unknown; error?: unknown } {
    const answer = this.answerCommand(command, args);
    if (!['list_projects', 'project_tasks', 'claims', 'worktrees'].includes(command) || !('ok' in answer))
      return answer;
    const { known, ...asked } = args;
    const digest = createHash('sha1')
      .update(JSON.stringify([command, asked, answer.ok]))
      .digest('hex');
    const tag = `"${digest.slice(0, 16)}"`;
    const body = known === tag ? null : answer.ok;
    this.reloads.push({ command, body: body !== null });
    return { ok: { tag, body } };
  }

  /** What the app's command answers: `{ok}`, or `{error}` as its `AppError` */
  private answerCommand(command: string, args: Record<string, unknown>): { ok?: unknown; error?: unknown } {
    const unknown = { error: { kind: 'not_found', message: 'unknown project' } };
    const views = (text: string) => {
      const parsed = JSON.parse(text) as Record<string, unknown>;
      delete parsed.generated_at;
      return parsed;
    };
    const project = String(args.project ?? '');
    const body = project === this.projectId ? this.body : this.others.get(project)?.body;
    switch (command) {
      case 'list_workspaces':
        return {
          ok: {
            workspaces: this.workspaceSummary(),
            recent: 'default',
          },
        };
      // Another workspace's list (`workspaces`): none of the fixture's projects are in it
      case 'list_projects':
        return (args.workspace ?? 'default') === 'default'
          ? { ok: { projects: this.projectList(), remote: this.remote } }
          : { ok: { projects: [], remote: [] } };
      // A remote project's routes, answered by atm on its machine (ATM-1039)
      case 'remote_request':
        return this.remoteAnswer(args);
      case 'subscribe_remote':
        return { ok: ++this.nextSubscription };
      case 'search':
        return { ok: this.search(String(args.q ?? '')) };
      case 'project_tasks': {
        this.projectTaskRequests++;
        if (!body) return unknown;
        const filters = args.filters as { archived?: boolean; collection?: string; limit?: unknown } | undefined;
        // A page of none (ATM-1218): what a project's page loads, as the load below with no task
        const none = filters?.limit === 0;
        const loaded = (text: string) => views(none ? withoutTasks(text) : text);
        // A page of a List query (ATM-1235), as the route answers it
        if (filters?.limit !== undefined && !none) {
          const answer = this.listAnswer(project, queryOfFilters(filters));
          return answer.status === 200
            ? { ok: views(answer.body) }
            : { error: { kind: answer.status === 404 ? 'not_found' : 'invalid', message: answer.body } };
        }
        if (filters?.collection === 'inbox')
          return project !== this.projectId
            ? unknown
            : { ok: loaded(asInboxViews(body, inboxFile(body, filters.archived ? this.inboxArchive : this.inbox))) };
        const archived = filters?.archived;
        if (archived)
          return this.archiveBody === null || project !== this.projectId
            ? { error: { kind: 'not_found', message: 'not found' } }
            : { ok: views(asTaskViews(body, this.archiveBody, true)) };
        return {
          ok: loaded(
            project === this.projectId
              ? this.servedViews(asTaskViews(body, this.archiveBody, false, this.registeredBodies))
              : asTaskViews(body),
          ),
        };
      }
      case 'project_stats': {
        if (!body || !isTaskFile(body)) return unknown;
        const query = new URLSearchParams();
        if (Array.isArray(args.tasks)) query.set('tasks', (args.tasks as string[]).join(','));
        if (typeof args.from === 'number') query.set('from', String(args.from));
        if (typeof args.to === 'number') query.set('to', String(args.to));
        return { ok: views(asStats(body, project === this.projectId ? this.archiveBody : null, query)) };
      }
      case 'project_sync':
        if (!body) return unknown;
        return { ok: views(this.syncAnswer(project)) };
      case 'project_graph': {
        const answer = this.graphAnswer(project);
        return answer === null ? unknown : { ok: views(answer) };
      }
      case 'project_sprints':
      case 'project_releases': {
        const answer = this.planAnswer(project, command === 'project_sprints' ? 'sprints' : 'releases');
        return answer === null ? unknown : { ok: views(answer) };
      }
      case 'project_history': {
        const answer = this.historyAnswer(project);
        return answer === null ? unknown : { ok: views(answer) };
      }
      case 'project_clashes':
        return { ok: views(this.clashesAnswer(project)) };
      case 'settle_clash': {
        const [status, answer] = this.settle(args.settlement as Record<string, unknown>, undefined);
        return status === 200
          ? { ok: views(JSON.stringify(answer)) }
          : { error: { kind: 'conflict', message: (answer as { error: string }).error } };
      }
      case 'project_work': {
        const answer = this.workAnswer(project);
        return answer === null ? unknown : { ok: views(answer) };
      }
      case 'project_task': {
        const answer = this.taskAnswer(
          project,
          String(args.key),
          typeof args.collection === 'string' ? args.collection : 'tasks',
        );
        return answer === null ? { error: { kind: 'not_found', message: 'no such task' } } : { ok: views(answer) };
      }
      case 'project_tally': {
        const filters = (args.filters ?? {}) as Record<string, unknown>;
        const answer = this.tallyAnswer(
          project,
          typeof filters.collection === 'string' ? filters.collection : 'tasks',
          queryOfFilters(filters),
        );
        return answer === null ? unknown : { ok: views(answer) };
      }
      case 'project_timeline': {
        if (!body || !isTaskFile(body)) return unknown;
        const query = new URLSearchParams();
        for (const name of ['from', 'to', 'bucket']) if (typeof args[name] === 'string') query.set(name, args[name]);
        this.timelineRequests.push(query.toString());
        return { ok: views(asTimeline(body, project === this.projectId ? this.archiveBody : null, query)) };
      }
      case 'timeline': {
        const query = new URLSearchParams();
        for (const name of ['from', 'to']) if (typeof args[name] === 'string') query.set(name, args[name]);
        this.timelineRequests.push(query.toString());
        return { ok: views(this.allTimeline(query)) };
      }
      // The user's customization (ATM-903): its revision named by a change, as the route's If-Match
      case 'customization':
        return {
          ok: {
            customization: this.customization,
            revision: `r${this.customizationRevision}`,
            kept: this.customizationKept,
          },
        };
      case 'customize': {
        this.customizationChanges.push({
          body: args.customization,
          ifMatch: typeof args.revision === 'string' ? args.revision : undefined,
          session: undefined,
        });
        if (typeof args.revision === 'string' && args.revision !== `r${this.customizationRevision}`)
          return { error: { kind: 'conflict', message: 'the customization changed since it was read' } };
        this.customization = args.customization;
        this.customizationKept = true;
        this.customizationRevision += 1;
        return { ok: { customization: this.customization, revision: `r${this.customizationRevision}`, kept: true } };
      }
      case 'project_reviews':
        return body ? { ok: this.reviewList ?? { reviews: [], you: 'Ana' } } : unknown;
      // The documents, as their routes answer them (ATM-809's specs open them in the app)
      case 'project_documents':
        if (project !== this.projectId) return unknown;
        this.documentListRequests.push(String(args.q ?? ''));
        return { ok: this.listedDocuments(String(args.q ?? '')) };
      case 'document': {
        // At a revision (a review's sides, ATM-883's specs in the app), as `setRevisionDocument` gave it
        const path = String(args.path ?? '');
        const missing = { error: { kind: 'not_found', message: 'not in the project' } };
        if (project !== this.projectId) return missing;
        if (typeof args.at === 'string') {
          const found = this.revisionDocuments.get(`${args.at}:${path}`);
          return found ? { ok: found } : missing;
        }
        // The working copy's, kept as the documents route answers it: its document, or a refusal as the app's error
        const found = this.documents.get(path);
        if (!found) return missing;
        if (found.status === 200) return { ok: found.body };
        const kinds: Record<number, string> = { 400: 'invalid', 403: 'refused', 404: 'not_found', 413: 'too_large' };
        const message = (found.body as { error?: string } | null)?.error ?? 'refused';
        return { error: { kind: kinds[found.status] ?? 'failed', message } };
      }
      case 'inbox_asked':
        return project === this.projectId ? { ok: { asked: this.askedOfYou } } : unknown;
      // An inbox item added and moved, as the task routes are (ATM-1182)
      case 'add_task':
      case 'move_task_status': {
        if (project !== this.projectId) return unknown;
        const [status, answered] =
          command === 'add_task'
            ? this.answerInbox({ add: String((args.task as { text?: string }).text ?? '') })
            : this.answerInbox({ move: [String(args.key), args.status as { status?: string; reason?: string }] });
        this.inboxChanges.push({ method: command, path: String(args.key ?? ''), body: args, session: undefined });
        if (status < 300) return { ok: answered };
        const kind = status === 404 ? 'not_found' : status === 400 ? 'invalid' : 'refused';
        return { error: { kind, message: (answered as { error: string }).error } };
      }
      case 'project_review': {
        const page = this.reviewPages.get(String(args.review));
        return page ? { ok: page } : { error: { kind: 'not_found', message: `no review ${String(args.review)}` } };
      }
      // A review's decision and its closing (ATM-784), and its comments, replies and drafts (ATM-883), recorded as the
      // routes' changes are, answered as they are
      case 'submit_review_decision':
      case 'close_review':
      case 'add_review_comment':
      case 'reply_to_review_comment':
      case 'add_review_draft':
      case 'update_review_draft':
      case 'remove_review_draft':
        this.reviewChanges.push({ method: command, path: String(args.review ?? ''), body: args, session: undefined });
        return this.reviewChangeAnswer.status < 300
          ? { ok: this.reviewChangeAnswer.body }
          : { error: { kind: 'refused', message: String((this.reviewChangeAnswer.body as { error?: string }).error) } };
      case 'claims':
        return body ? { ok: { claims: this.claimsBody ? JSON.parse(this.claimsBody).claims : [] } } : unknown;
      case 'worktrees':
        return body
          ? { ok: { worktrees: this.worktreesBody ? JSON.parse(this.worktreesBody).worktrees : [] } }
          : unknown;
      case 'subscribe_links': {
        this.linkChannel = channelId(args.channel);
        const first = this.startLink;
        this.startLink = null;
        return { ok: first };
      }
      case 'subscribe_workspace':
      case 'subscribe_project': {
        const id = ++this.nextSubscription;
        this.subscriptions.set(id, {
          workspace: String(args.workspace),
          project: command === 'subscribe_project' ? project : null,
          channel: channelId(args.channel),
        });
        return { ok: id };
      }
      case 'unsubscribe':
        return { ok: this.subscriptions.delete(Number(args.id)) };
      case 'check_update':
        this.updateCalls.push(command);
        if (this.updateCheckFails) return { error: { kind: 'failed', message: this.updateCheckFails } };
        return {
          ok: this.update
            ? { status: 'available', update: this.update }
            : { status: 'up_to_date', current_version: '0.34.0' },
        };
      case 'restart_app':
        this.updateCalls.push(command);
        return { ok: null };
      case 'agents_status':
        this.agentCalls.push(command);
        return { ok: this.harnessStatus() };
      case 'connect_agents': {
        const id = String(args.harness);
        this.agentCalls.push(`${command} ${id}`);
        const status = this.harnessStatus().find((h) => h.harness === id);
        if (!status) return { error: { kind: 'invalid', message: `no harness '${id}'` } };
        const before = this.agentsConnected.has(id);
        this.agentsConnected.add(id);
        return {
          ok: {
            written: AGENT_SKILLS.map((skill) => ({
              harness: id,
              skill,
              path: `${status.folder}/${skill}`,
              how: 'link',
              action: before ? 'unchanged' : 'installed',
            })),
            refused: [],
          },
        };
      }
      // The window (T-511): macOS's, as the app on a Mac answers
      case 'shell':
        return { ok: this.windowShell };
      case 'minimize':
      case 'toggle_maximize':
      case 'close_window':
      case 'start_dragging':
        this.windowCalls.push(command);
        return { ok: null };
      // A short definition of the app's menus (its own tests check the whole one)
      case 'menu':
        return {
          ok: [
            {
              label: 'View',
              windows: false,
              entries: [
                {
                  type: 'item',
                  action: { kind: 'show_kanban' },
                  label: 'Kanban',
                  accelerator: 'Alt+CmdOrCtrl+Digit2',
                  checked: false,
                },
                {
                  type: 'item',
                  action: { kind: 'show_list' },
                  label: 'List',
                  accelerator: 'Alt+CmdOrCtrl+Digit3',
                  checked: false,
                },
                { type: 'separator' },
                { type: 'item', action: { kind: 'reload' }, label: 'Reload', accelerator: null, checked: null },
              ],
            },
          ],
        };
      case 'set_title':
        this.windowTitles.push(String(args.title));
        return { ok: null };
      // The windows' tabs kept for the next start, and the badge (T-518)
      case 'restored_tabs': {
        const restored = this.restoredTabs;
        this.restoredTabs = null;
        return { ok: restored };
      }
      case 'save_tabs':
        this.savedTabs = args.tabs as KeptTabs;
        return { ok: null };
      // The workspaces' pinned tabs, shared by the app's windows (ATM-842)
      case 'pinned_tabs':
        return { ok: this.pins };
      case 'set_pinned_tabs': {
        const addresses = args.addresses as string[];
        if (addresses.length) this.pins[String(args.workspace)] = addresses;
        else delete this.pins[String(args.workspace)];
        return { ok: null };
      }
      case 'subscribe_pinned_tabs':
        this.pinChannel = channelId(args.channel);
        return { ok: null };
      // A Reload (ATM-584): as the app, the window's tabs come back and its page loads again from the app's page (here
      // the test server's root, which serves the same page), never from the route it was at
      case 'reload_window':
        this.windowCalls.push(command);
        this.restoredTabs = this.savedTabs;
        setTimeout(() => void this.page.evaluate(() => location.assign('/')).catch(() => {}), 0);
        return { ok: null };
      case 'needs_you':
        this.needsYouCalls.push(args as TasksServer['needsYouCalls'][number]);
        return { ok: null };
      case 'open_url':
        this.openedUrls.push(String(args.url));
        return { ok: null };
      // The machines (ATM-1037): the suggestions, and each add played as the next script says
      case 'machine_suggestions':
        return { ok: { suggestions: this.machineSuggestions } };
      // A machine's projects (ATM-1038): its catalog as `machineCatalogs` gives it, the additions recorded
      // ATM-1042: the workspaces using them, the default's remote projects as `remoteProject` lists them
      case 'list_machines':
        return {
          ok: {
            machines: this.machines,
            uses: this.remote.length ? [{ workspace: 'default', entries: this.remote }] : [],
          },
        };
      case 'remove_machine': {
        this.machineCalls.push({ command, args });
        const gone = this.machines.find((m) => m.id === args.machine);
        if (!gone) return { error: { kind: 'not_found', message: `no machine ${String(args.machine)}` } };
        this.machines = this.machines.filter((m) => m !== gone);
        const listed = this.remote.some((r) => r.machine === gone.id);
        this.remote = this.remote.filter((r) => r.machine !== gone.id);
        return { ok: { machine: gone, workspaces: listed ? ['default'] : [] } };
      }
      case 'machine_projects':
        this.machineCalls.push({ command, args });
        return { ok: this.machineCatalogs[String(args.machine)] ?? { workspaces: [] } };
      case 'add_remote_projects':
        this.machineCalls.push({ command, args });
        return { ok: { added: Array.isArray(args.projects) ? args.projects.length : 1 } };
      case 'rename_machine':
        this.machineCalls.push({ command, args });
        return { ok: { id: args.machine, name: args.name } };
      // A new window at an address (T-514, ATM-699's menus): recorded, as the app would open it
      case 'open_window':
        this.openedWindows.push(String(args.address));
        return { ok: null };
      // The menu (T-512)
      case 'subscribe_menu':
        this.menuChannel = channelId(args.channel);
        return { ok: null };
      case 'menu_state':
        this.menuState = args.shown as Record<string, unknown>;
        return { ok: null };
      case 'logo': {
        const svg = this.logos.get(project);
        return svg ? { ok: { content_type: 'image/svg+xml', data: [...Buffer.from(svg)] } } : { ok: null };
      }
      // An image file of the default project, as the files route serves it (ATM-898: a document's relative image)
      case 'file': {
        const path = String(args.path ?? '');
        const at = typeof args.at === 'string' ? args.at : null;
        this.fileRequests.push(at ? `${path}@${at}` : path);
        const image = project === this.projectId ? this.images.get(at ? `${at}:${path}` : path) : undefined;
        return image
          ? { ok: { content_type: image.contentType, data: [...image.body] } }
          : { error: { kind: 'not_found', message: 'not in the project' } };
      }
      // The Workspaces screen's (ATM-844): a workspace's members, and a removal, applied to the fake as its route is
      case 'workspace_members':
        return { ok: { members: this.membersOf(String(args.workspace ?? '')), remote: this.remote } };
      // A project atm knows added to a workspace (ATM-845: a project's right-click), as its route is
      case 'add_workspace_project': {
        const to = String(args.workspace ?? '');
        const from = (args.from ?? {}) as { kind?: string; workspace?: string; project?: string };
        this.workspaceChanges.push({ method: command, path: `${to}/${from.project}`, body: from, session: undefined });
        const [status, answer] = this.changeWorkspaces('POST', to, undefined, {
          workspace: from.workspace,
          project: from.project,
        });
        return status < 300
          ? { ok: answer }
          : { error: { kind: 'not_found', message: 'error' in answer ? answer.error : 'refused' } };
      }
      // A project moved in a workspace's order (ATM-904: the sidebar's Projects rows), as its route is
      case 'move_workspace_project': {
        const [w, p] = [String(args.workspace ?? ''), String(args.project ?? '')];
        const body = { before: args.before ?? null };
        this.workspaceChanges.push({ method: command, path: `${w}/${p}`, body, session: undefined });
        const [status, answer] = this.changeWorkspaces('PATCH', w, p, body);
        return status < 300
          ? { ok: answer }
          : {
              error: {
                kind: status === 400 ? 'invalid' : 'not_found',
                message: 'error' in answer ? answer.error : 'refused',
              },
            };
      }
      // A remote entry taken off the workspace (ATM-1107), as atm-lib's `remove_from_workspace`: a project by its ID on
      // the machine, or all of a machine workspace's without one
      case 'remove_remote_project': {
        const project = (args.project as string | null | undefined) ?? null;
        this.workspaceChanges.push({
          method: command,
          path: `${args.workspace}/${args.machine}/${args.serverWorkspace}/${project ?? '*'}`,
          body: {},
          session: undefined,
        });
        const before = this.remote.length;
        this.remote = this.remote.filter(
          (e) =>
            !(
              e.machine === args.machine &&
              e.workspace === args.serverWorkspace &&
              (project === null ? e.all === true : e.all !== true && e.id === project)
            ),
        );
        return { ok: { removed: this.remote.length < before } };
      }
      case 'remove_workspace_project': {
        const [w, p] = [String(args.workspace ?? ''), String(args.project ?? '')];
        this.workspaceChanges.push({ method: command, path: `${w}/${p}`, body: {}, session: undefined });
        const [status, answer] = this.changeWorkspaces('DELETE', w, p, {});
        return status < 300
          ? { ok: answer }
          : { error: { kind: 'not_found', message: 'error' in answer ? answer.error : 'refused' } };
      }
      // A workspace made, changed or deleted in the app (ATM-885's specs pick an icon there), as its route is
      case 'create_workspace':
      case 'edit_workspace':
      case 'delete_workspace': {
        const w = String(args.workspace ?? '');
        const given = (command === 'create_workspace' ? args.look : args.edit) as Record<string, unknown> | undefined;
        this.workspaceChanges.push({ method: command, path: w, body: given ?? {}, session: undefined });
        const [status, answer] =
          command === 'create_workspace'
            ? this.changeWorkspaces('POST', undefined, undefined, { id: w, ...given })
            : this.changeWorkspaces(command === 'edit_workspace' ? 'PATCH' : 'DELETE', w, undefined, given ?? {});
        return status < 300
          ? { ok: answer }
          : {
              error: {
                kind: status === 409 ? 'conflict' : 'not_found',
                message: 'error' in answer ? answer.error : 'refused',
              },
            };
      }
      default:
        return { error: { kind: 'not_found', message: `no command ${command}` } };
    }
  }

  /** Register another project, served under p/<id>/ (a fixture by name or inline tasks), with an optional summary
   * (summary() makes one) for api/projects. */
  addProject(id: string, data: string | TasksData, name = id, summary: Record<string, unknown> | null = null) {
    this.others.set(id, { name, body: toBody(data), summary });
    asTaskViews(toBody(data)); // worked out now, not during a request
    return this;
  }

  /** Register a project (a fixture by name or inline tasks) for atm only, not the page: the default project's task
   * views show its tasks that a reference names, as atm finds them there (ADR-007 §7, T-549) */
  registerForAtm(data: string | TasksData) {
    this.registeredBodies.push(toBody(data));
    return this;
  }

  /** Give the default project the summary atm serve would: atm-cli's own, of what is served at each request (its
   * `next` is the Kanban's Next up). Off by default, so the overview shows the default project without numbers. */
  withAtmSummary() {
    this.summarized = true;
    return this;
  }

  /** Answer __atm/whoami with this dashboard build (and atm version), as a server restarted on a new atm would. */
  async serverBuild(build: string, version?: string) {
    await this.page.route(/\/__atm\/whoami$/, (route) =>
      route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ atm: true, build, ...(version ? { version } : {}) }),
      }),
    );
    return this;
  }

  /** List a registered project whose folder is gone (missing, no summary, no files). */
  goneProject(id: string, name = id) {
    this.gone.set(id, name);
    return this;
  }

  /** The remote projects api/projects lists beside its own (ATM-1043), as atm-lib's listing gives them */
  private remote: Record<string, unknown>[] = [];

  /** List a remote project: on another machine, which atm serve only lists (ATM-1043) */
  remoteProject(entry: Record<string, unknown>) {
    this.remote.push(entry);
    return this;
  }

  /** api/projects lists nothing, as for a user who hasn't registered a project yet. */
  noProjects() {
    this.listed = false;
    return this;
  }

  /** Serve claims.json (the `atm` claims snapshot); null makes it a 404 again. */
  claims(claims: Record<string, unknown>[] | null) {
    this.claimsBody = claims === null ? null : JSON.stringify({ generated_at: '2026-01-01T00:00:00Z', claims });
    return this;
  }

  /** Serve tasks-archive.json (a fixture by name or inline tasks); null makes it a 404 (no archive) again. */
  archive(data: string | TasksData | null) {
    this.archiveBody = data === null ? null : toBody(data);
    this.warm();
    return this;
  }

  /** Serve a fixture by name (tests/fixtures/<name>.json) or an inline object, as the default project's tasks.json. */
  /** New data, served from now on; the page isn't told until `changed()` (atm's watcher noticing it) */
  use(data: string | TasksData) {
    this.body = toBody(data);
    this.status = 200;
    this.version++;
    this.warm();
    return this;
  }

  /** The page's waits for a change (ATM-1213), each answered when it comes */
  private waiting: (() => void)[] = [];
  /** How many waits for a change the page has sent */
  waitsForChanges = 0;

  /** Answer the page's waits for a change, as atm serve does when the project changes: the page reads again */
  changed() {
    for (const answer of this.waiting.splice(0)) answer();
    return this;
  }

  /** Work out the task views and the whole project's stats now, when the data is set, so no request waits for atm:
   * the timing tests measure them, and atm runs in this process, so a request working one out holds up the others */
  private warm() {
    if (this.body !== null) asTaskViews(this.body, this.archiveBody);
    if (this.body !== null && this.archiveBody !== null) asTaskViews(this.body, this.archiveBody, true);
    if (this.body !== null && isTaskFile(this.body)) asStats(this.body, this.archiveBody, new URLSearchParams());
  }

  fail(status = 404) {
    this.status = status;
    this.body = 'not found';
    this.version++;
    return this;
  }
}

type Fixtures = { tasksServer: TasksServer; externalRequestGuard: void; cspGuard: void; sandboxRefusals: string[] };

export const test = base.extend<Fixtures>({
  tasksServer: async ({ page }, use) => {
    const server = new TasksServer(page);
    await server.install();
    // atm works the figures out to its now (ATM-722: the stats): a spec that fixes the page's clock runs atm at that
    // time too, so both say the same
    const setFixedTime = page.clock.setFixedTime.bind(page.clock);
    page.clock.setFixedTime = async (time) => {
      atmNowFor(new Date(time));
      return setFixedTime(time);
    };
    await use(server);
    atmNowFor(undefined);
  },

  // The dashboard promises zero external dependencies: any non-localhost request fails the test.
  externalRequestGuard: [
    async ({ page }, use) => {
      const external: string[] = [];
      page.on('request', (req) => {
        const { protocol, hostname } = new URL(req.url());
        if ((protocol === 'http:' || protocol === 'https:') && hostname !== 'localhost') external.push(req.url());
      });
      await use();
      expect(external, 'external requests').toEqual([]);
    },
    { auto: true },
  ],

  // The page runs under the Content-Security-Policy atm serve sends (serve.mjs sends the same, T-226): anything it
  // blocks (an inline script, a style, an image, a request) fails the test, so the policy and the dashboard agree.
  // CompMD's sandbox frames (T-285) have a policy of their own, which refuses what untrusted text tries there: those
  // refusals are the sandbox working, kept apart in `sandboxRefusals` for a test to look at.
  cspGuard: [
    async ({ page, sandboxRefusals }, use) => {
      const violations: string[] = [];
      page.on('console', (msg) => {
        if (!/Content Security Policy/i.test(msg.text())) return;
        if (msg.location().url.includes('/assets/compmd/')) sandboxRefusals.push(msg.text());
        else violations.push(msg.text());
      });
      await use();
      expect(violations, 'Content-Security-Policy violations').toEqual([]);
    },
    { auto: true },
  ],
  sandboxRefusals: async ({}, use) => {
    await use([]);
  },
});

/**
 * Serve `data` as tasks.json and open the dashboard.
 * Auto-refresh is switched off (unless `autoRefresh: true`) so background reloads can't interfere with what a
 * test checks. It is only set when no preference is stored yet, so a test that changes it and reloads keeps its choice.
 */
export async function openDashboard(
  page: Page,
  tasksServer: TasksServer,
  data: string | TasksData,
  {
    autoRefresh = false,
    tab,
    graphAutoFit = true,
  }: {
    autoRefresh?: boolean;
    tab?: ViewId;
    /** false: the project's view starts with the graph's auto-fit off (T-341), as before it existed */
    graphAutoFit?: boolean;
  } = {},
) {
  if (!autoRefresh) {
    await page.addInitScript((key) => {
      try {
        const prefs = JSON.parse(localStorage.getItem(key) || '{}');
        if (!('autoRefresh' in prefs)) localStorage.setItem(key, JSON.stringify({ ...prefs, autoRefresh: false }));
      } catch {
        // storage unavailable: the dashboard falls back to its defaults
      }
    }, PREFS_KEY);
  }
  tasksServer.use(data);
  if (!graphAutoFit) {
    // The browser tab's view of the project (view-store.ts projectKey: the tab, '' in a browser, and the server's
    // project id), in the window's session (ATM-894)
    await page.addInitScript((key) => {
      try {
        const view = JSON.parse(sessionStorage.getItem(key) || '{}');
        if (!('graphAutoFit' in view)) sessionStorage.setItem(key, JSON.stringify({ ...view, graphAutoFit: false }));
      } catch {
        // storage unavailable: the dashboard falls back to its defaults
      }
    }, `atm-dashboard:tab-view:|id:${tasksServer.projectId}`);
  }
  await page.goto(tab ? `/projects/${encodeURIComponent(tasksServer.projectId)}/${tab}` : '/');
}

/** Follow a link to `address` in the page (`/projects/fixture/list?doc=docs/x.md`), as a link in task text or another
 * page does: the dashboard moves there without loading again (T-429) */
export async function follow(page: Page, address: string) {
  await page.evaluate((href) => {
    const link = document.createElement('a');
    link.href = href;
    document.body.append(link);
    link.click();
    link.remove();
  }, address);
}

/** Focus the dependency graph once it takes keys (ATM-742): it does from the moment it is laid out in its panel,
 * which is when it sets its SVG's viewBox (DepGraph's `active`). A key pressed before that is dropped, and under a
 * loaded run the page can still be laying it out when a test presses one */
export async function focusGraph(page: Page) {
  await expect(page.locator('#dep-graph')).toHaveAttribute('viewBox', /\S/);
  await page.locator('#graph-container').focus();
}

/** The Activity pill's bars and line as drawn (ATM-739): each bar's place, size and color, and the line's path */
export async function sparkline(page: Page): Promise<string[]> {
  const svg = page.locator('#activity-card svg.sparkline');
  await expect(svg).toBeVisible();
  return svg.evaluate((s) => [
    ...[...s.querySelectorAll('rect')].map((r) =>
      ['x', 'y', 'width', 'height', 'fill'].map((a) => r.getAttribute(a)).join(' '),
    ),
    s.querySelector('path')?.getAttribute('d') ?? '',
  ]);
}

/** The page's address as the dashboard writes it: its path and query (`/projects/fixture/list?about`) */
export function addressOf(page: Page): string {
  const url = new URL(page.url());
  return url.pathname + url.search;
}

/** A project's view, or one of All projects' (`overview: true`), as a user reaches it: its tab (ATM-902), or, with
 * none (a page without its row of tabs), the view's address as a link to it would */
export async function openView(page: Page, view: string, { overview = false } = {}) {
  const tab = page.locator(overview ? `#overview-tab-${view}` : `#tab-${view}`);
  if (await tab.count()) return tab.click();
  const { pathname } = new URL(page.url());
  const workspace = /^\/w\/[^/]+/.exec(pathname)?.[0] ?? '';
  const project = /^((?:\/w\/[^/]+)?\/projects\/[^/]+)/.exec(pathname)?.[1];
  if (overview) return follow(page, `${workspace}/${view}`);
  if (!project) throw new Error(`openView: no tab and no project in ${pathname}`);
  await follow(page, `${project}/${view}`);
}

/** Open the filter panel (Phase, Type and Status buttons) under the search line, if it isn't open yet. */
export async function openFilters(page: Page) {
  const toggle = page.locator('#filters-toggle');
  if ((await toggle.getAttribute('aria-expanded')) !== 'true') await toggle.click();
  await expect(page.locator('#filter-panel')).toBeVisible();
}

/** Close the filter popup (Escape), as a click outside it would, so what's under it can be clicked. */
export async function closeFilters(page: Page) {
  // A click outside it, on the title; not Escape, which in the search box also clears the search
  if ((await page.locator('#filters-toggle').getAttribute('aria-expanded')) === 'true')
    await page.locator('#dashboard-title').click();
  await expect(page.locator('#filter-panel')).toBeHidden();
}

/** "N of M tasks": how many tasks the search and filters leave, at the top of the filter popup (T-323). */
export function matchCount(page: Page) {
  return page.locator('#match-count');
}

/** Open a menu in the top bar (refresh, appearance) unless it is open already. */
export async function openMenu(page: Page, button: string) {
  const b = page.locator(button);
  if ((await b.getAttribute('aria-expanded')) !== 'true') await b.click();
}

export function filterButton(page: Page, group: FilterGroup, value: string) {
  return page.locator(`.filter-btn[data-filter="${group}"][data-value="${value}"]`);
}

/** IDs of the task cards currently shown, in display order. */
export function visibleCardIds(page: Page) {
  return page.locator('.task-card').evaluateAll((cards) => cards.map((c) => (c as HTMLElement).dataset.id));
}
