import type { PageRouteId, RouteParams } from '$app/types';
import { params as MATCHERS, SETTINGS_SECTIONS } from '../params';

export { SETTINGS_SECTIONS };

/** The All projects page's tabs (T-259): the project cards, the board of every project's tasks and their list
 * (ATM-752), every project's progress (T-329), agents (T-333) or sprints and releases over time (ATM-818), and all
 * reviews (ATM-575) */
export const OVERVIEW_TABS = ['projects', 'board', 'list', 'progress', 'agents', 'timeline', 'reviews'] as const;
export type OverviewTab = (typeof OVERVIEW_TABS)[number];

export function isOverviewTab(value: unknown): value is OverviewTab {
  return OVERVIEW_TABS.includes(value as OverviewTab);
}

/** The All projects page's paths: its tabs */
export const OVERVIEW_PATHS = OVERVIEW_TABS;
type OverviewPath = (typeof OVERVIEW_PATHS)[number];
const isOverviewPath = (value: unknown): value is OverviewPath => OVERVIEW_PATHS.includes(value as OverviewPath);

const NEW_TAB = 'new';
const WORKSPACES = 'workspaces';
const SETTINGS = 'settings';
const HELP = 'help';
/** All projects' level in the zoom shell (docs/zoom-shell-design.md §2): its views as tiles */
const ALL_LEVEL = 'all';
export type SettingsSection = (typeof SETTINGS_SECTIONS)[number];
const isSettingsSection = (value: unknown): value is SettingsSection =>
  SETTINGS_SECTIONS.includes(value as SettingsSection);

const PATH_KEYS = [
  'workspace',
  'project',
  'overview',
  'view',
  'review',
  'section',
  'taskpage',
  'docpage',
  NEW_TAB,
  WORKSPACES,
  SETTINGS,
  HELP,
  ALL_LEVEL,
] as const;
const REVIEWS = 'reviews';
const TASKS = 'tasks';
const DOCUMENTS = 'documents';
/** A review page's sub-tabs (ATM-697): the Overview at the review's own path, the others after it (…/<CR>/diffs) */
export const REVIEW_SECTIONS = ['overview', 'diffs', 'comments'] as const;
export type ReviewSection = (typeof REVIEW_SECTIONS)[number];
const isSection = (value: unknown): value is ReviewSection => REVIEW_SECTIONS.includes(value as ReviewSection);
const LEGACY_KEYS = ['project', 'overview', 'view', 'sprint', 'doc', 'about', 'help'];
const PROJECTS = 'projects';
/** A remote project's ID in the page (`<id>@<machine>`, ATM-1040): an ID, one `@`, and a machine's ID as atm takes one
 * (1 to 32 letters, digits and `-`, not starting with `-`) */
export const REMOTE_PROJECT = /^([^@/]+)@([A-Za-z0-9][A-Za-z0-9-]{0,31})$/;

const DEFAULT_WORKSPACE = 'default';

function decode(segment: string): string | null {
  try {
    return decodeURIComponent(segment);
  } catch {
    return null;
  }
}

type BaseRoute = Exclude<PageRouteId, `/w/[workspace]${string}`>;
type RouteKey = Exclude<(typeof PATH_KEYS)[number], 'workspace'>;

/** A page's route (SvelteKit's, under `src/routes/`) and what it stands for: the address parameters it always sets, those
 * its segments give (by the segment's name), and its place among the zoom shell's levels */
interface Route<R extends BaseRoute> {
  fixed: Partial<Record<RouteKey, string>>;
  named: Partial<Record<RouteKey, keyof RouteParams<R> & string>>;
  place: (segments: RouteParams<R>, workspace: string) => Place;
}

const projectScope = (id: string): Scope => ({ kind: 'project', id });
const ALL: Scope = { kind: 'all' };

/** Every page route but its twin under `/w/[workspace]`, the more specific first, as SvelteKit ranks them: literal
 * segments, then those a matcher checks, then the rest */
const ROUTES: { [R in BaseRoute]: Route<R> } = {
  '/': { fixed: {}, named: {}, place: (_, workspace) => ({ level: 'workspace', workspace }) },
  '/projects': {
    fixed: { overview: '', view: PROJECTS },
    named: {},
    place: (_, workspace) => ({ level: 'workspace', workspace }),
  },
  '/workspaces': { fixed: { [WORKSPACES]: '' }, named: {}, place: () => ({ level: 'workspaces' }) },
  '/new': { fixed: { [NEW_TAB]: '' }, named: {}, place: () => ({ level: 'page', page: 'new' }) },
  '/help': { fixed: { [HELP]: '' }, named: {}, place: () => ({ level: 'page', page: 'help' }) },
  '/settings/[[section=settings]]': {
    fixed: { [SETTINGS]: '' },
    named: { [SETTINGS]: 'section' },
    place: () => ({ level: 'page', page: 'settings' }),
  },
  '/all': {
    fixed: { [ALL_LEVEL]: '' },
    named: {},
    place: (_, workspace) => ({ level: 'project', workspace, scope: ALL }),
  },
  '/all/projects': {
    fixed: { overview: '', view: PROJECTS, [ALL_LEVEL]: '' },
    named: {},
    place: (_, workspace) => ({ level: 'view', workspace, scope: ALL, view: PROJECTS }),
  },
  '/projects/[id]': {
    fixed: {},
    named: { project: 'id' },
    place: ({ id }, workspace) => ({ level: 'project', workspace, scope: projectScope(id) }),
  },
  '/projects/[id]/tasks/[task]': {
    fixed: { view: TASKS },
    named: { project: 'id', taskpage: 'task' },
    place: ({ id, task }, workspace) => ({ level: 'item', workspace, project: id, item: { kind: 'task', key: task } }),
  },
  '/projects/[id]/reviews/[review]': {
    fixed: { view: REVIEWS },
    named: { project: 'id', review: 'review' },
    place: ({ id, review }, workspace) => ({
      level: 'item',
      workspace,
      project: id,
      item: { kind: 'review', id: review },
    }),
  },
  '/projects/[id]/reviews/[review]/[section=section]': {
    fixed: { view: REVIEWS },
    named: { project: 'id', review: 'review', section: 'section' },
    place: ({ id, review }, workspace) => ({
      level: 'item',
      workspace,
      project: id,
      item: { kind: 'review', id: review },
    }),
  },
  '/projects/[id]/[tab=view]': {
    fixed: {},
    named: { project: 'id', view: 'tab' },
    place: ({ id, tab }, workspace) => ({ level: 'view', workspace, scope: projectScope(id), view: tab }),
  },
  '/projects/[id]/documents/[...path]': {
    fixed: { view: DOCUMENTS },
    named: { project: 'id', docpage: 'path' },
    place: ({ id, path }, workspace) => ({ level: 'item', workspace, project: id, item: { kind: 'document', path } }),
  },
  '/[tab=overview]': {
    fixed: { overview: '' },
    named: { view: 'tab' },
    place: ({ tab }, workspace) => ({ level: 'view', workspace, scope: ALL, view: tab }),
  },
};
const ROUTE_IDS = Object.keys(ROUTES) as BaseRoute[];

/** A route's segment, as SvelteKit writes it: a literal, or a parameter (`[id]`), optional (`[[section]]`), the rest of
 * the path (`[...path]`), or checked by one of `src/params.ts`'s matchers (`[tab=view]`) */
type RouteSegment = { literal: string } | RouteParameter;
interface RouteParameter {
  name: string;
  optional: boolean;
  rest: boolean;
  matcher: keyof typeof MATCHERS | null;
}

const PARAMETER = /^\[(\[)?(\.\.\.)?(\w+)(?:=(\w+))?\]\]?$/;

function routeSegments(route: BaseRoute): RouteSegment[] {
  return route
    .split('/')
    .filter(Boolean)
    .map((part) => {
      const parameter = PARAMETER.exec(part);
      if (!parameter) return { literal: part };
      const [, optional, rest, name, matcher] = parameter;
      return { name, optional: !!optional, rest: !!rest, matcher: (matcher as keyof typeof MATCHERS) ?? null };
    });
}

function accepts(segment: RouteParameter, value: string): boolean {
  if (!segment.matcher) return true;
  const result = MATCHERS[segment.matcher]['~standard'].validate(value);
  return !(result instanceof Promise) && !result.issues;
}

/** A path matched to its route: the route, and what its parameters' segments hold */
interface MatchedPage {
  route: BaseRoute;
  values: Record<string, string>;
}

function matchRoute(route: BaseRoute, segments: readonly string[]): MatchedPage | null {
  const values: Record<string, string> = {};
  let at = 0;
  for (const segment of routeSegments(route)) {
    if ('literal' in segment) {
      if (segments[at] !== segment.literal) return null;
      at++;
    } else if (segment.rest) {
      if (at >= segments.length) return null;
      values[segment.name] = segments.slice(at).join('/');
      at = segments.length;
    } else if (at < segments.length && accepts(segment, segments[at])) {
      values[segment.name] = segments[at++];
    } else if (!segment.optional) {
      return null;
    }
  }
  return at === segments.length ? { route, values } : null;
}

function pageOf(segments: readonly string[]): MatchedPage | null {
  for (const route of ROUTE_IDS) {
    const page = matchRoute(route, segments);
    if (page) return page;
  }
  return null;
}

const keyOrder = (key: string) => (PATH_KEYS as readonly string[]).indexOf(key);

function routeKeys(page: MatchedPage): [string, string][] {
  const { fixed, named } = ROUTES[page.route];
  const keys: Record<string, string> = { ...fixed };
  for (const [key, name] of Object.entries(named)) if (page.values[name] !== undefined) keys[key] = page.values[name];
  return Object.entries(keys).sort(([a], [b]) => keyOrder(a) - keyOrder(b));
}

/** The route `params` are best written as: the one whose parameters say the most of them, the address keys it takes */
function routeFor(params: URLSearchParams): MatchedPage & { keys: Set<string> } {
  const view = params.get('view');
  const value = (key: string) =>
    key === 'view' && params.has('overview') && !(view && isOverviewPath(view)) ? PROJECTS : params.get(key);
  let best: MatchedPage & { keys: Set<string> } = { route: '/', values: {}, keys: new Set() };
  for (const route of ROUTE_IDS) {
    const { fixed, named } = ROUTES[route];
    const fills = (key: string) => key in named;
    if (!Object.entries(fixed).every(([key, v]) => (fills(key) ? params.has(key) : value(key) === v))) continue;
    const keys = new Set(Object.keys(fixed));
    const values: Record<string, string> = {};
    const segments = routeSegments(route);
    const fits = Object.entries(named).every(([key, name]) => {
      const segment = segments.find((s): s is RouteParameter => 'name' in s && s.name === name)!;
      const given = value(key);
      if (given && accepts(segment, given)) {
        values[name] = given;
        keys.add(key);
        return true;
      }
      return segment.optional;
    });
    if (fits && keys.size > best.keys.size) best = { route, values, keys };
  }
  return best;
}

function encodeSegment(value: string): string {
  const encoded = encodeURIComponent(value);
  return REMOTE_PROJECT.test(value) ? encoded.replace('%40', '@') : encoded;
}

/** The path of `route` in `workspace`, its parameters' segments filled from `values`, as SvelteKit's `resolve` does */
function pathOf<R extends BaseRoute>(workspace: string, route: R, values: RouteParams<R>): string {
  const filled: Record<string, string | undefined> = values;
  const parts = routeSegments(route).flatMap((segment) => {
    if ('literal' in segment) return [segment.literal];
    const value = filled[segment.name];
    if (value === undefined) return [];
    return segment.rest
      ? value.split('/').map((s) => encodeURIComponent(s).replace(/%3A/g, ':'))
      : [encodeSegment(value)];
  });
  const prefix = workspace !== DEFAULT_WORKSPACE ? `/w/${encodeURIComponent(workspace)}` : '';
  return prefix + (parts.length ? `/${parts.join('/')}` : '') || '/';
}

/** An address's path: its workspace, and the page its route matches (none for a path the dashboard has no page for) */
function locate(address: string): { workspace: string | null; page: MatchedPage | null } {
  const q = address.indexOf('?');
  const path = (q >= 0 ? address.slice(0, q) : address).split('#')[0];
  const decoded = path.split('/').filter(Boolean).map(decode);
  if (!decoded.every((s): s is string => s !== null && s !== '' && s !== '.' && s !== '..'))
    return { workspace: null, page: null };
  let segments = decoded as string[];
  let workspace: string | null = null;
  if (segments[0] === 'w' && segments[1]) {
    if (segments[1] !== DEFAULT_WORKSPACE) workspace = segments[1];
    segments = segments.slice(2);
  }
  return { workspace, page: pageOf(segments) };
}

/** An address's parameters: `/projects/demo/list?sprint=a` → project=demo, view=list, sprint=a. A path the dashboard
 * has no page for names none (the landing page). */
export function addressParams(address: string): URLSearchParams {
  const q = address.indexOf('?');
  const query = q >= 0 ? address.slice(q + 1).split('#')[0] : '';
  const params = new URLSearchParams();
  const { workspace, page } = locate(address);
  if (workspace) params.set('workspace', workspace);
  if (page) for (const [key, value] of routeKeys(page)) params.set(key, value);
  for (const [key, value] of new URLSearchParams(query)) {
    if (key === 'view' ? !params.has('project') && !params.has('overview') : keyOrder(key) < 0)
      params.append(key, value);
  }
  return params;
}

/** The address for `params`: the page as a path, the rest as the query, a flag without "=" (`?about`). Slashes,
 * colons and commas stay readable (`?doc=docs/x.md:L40`, `?sprint=Library,%20gallery`). */
export function formatAddress(params: URLSearchParams): string {
  const page = routeFor(params);
  const path = pathOf(params.get('workspace') ?? DEFAULT_WORKSPACE, page.route, page.values);
  const parts = [...params]
    .filter(([key]) => (key === 'view' ? !page.keys.has(key) : keyOrder(key) < 0))
    .map(([key, value]) =>
      value === ''
        ? encodeURIComponent(key)
        : `${encodeURIComponent(key)}=${encodeURIComponent(value).replace(/%2C/g, ',').replace(/%2F/g, '/').replace(/%3A/g, ':')}`,
    );
  return parts.length ? `${path}?${parts.join('&')}` : path;
}

/** The dashboard's page paths, as `src/routes/` has them and `atm serve` answers them (atm-api's pages.rs):
 * `/`, `/projects`, `/projects/<id>`, `/projects/<id>/<tab>`, `/projects/<id>/reviews/<CR>` (and its sub-tabs,
 * `…/<CR>/diffs` and `…/<CR>/comments`, ATM-697), `/projects/<id>/tasks/<key>` (a task's page, ATM-805),
 * `/projects/<id>/documents/<path>` (a document's page, ATM-806: its segments, never `.` or `..`), `/board`, `/list`,
 * `/progress`, `/agents`, `/timeline` (ATM-818), `/reviews` (ATM-575), `/new` (ATM-751), `/workspaces` (ATM-844),
 * `/settings` (and `/settings/<section>`, one of `SETTINGS_SECTIONS`), `/help` (ATM-964), `/all` and `/all/projects`
 * (the zoom shell's All projects level and its Overview, ATM-1393, ATM-1409), each also under `/w/<w>`
 * (and `/w/<w>` itself). A remote project's `<id>` is `<id>@<machine>` (ATM-1040, docs/remote-projects-design.md §5.3),
 * its machine's ID as atm takes one: `@` nowhere else */
export const PAGE_PATH = new RegExp(
  String.raw`^(?:\/w\/[^/]+)?(?:\/(?:projects(?:\/[^/@]+(?:@[A-Za-z0-9][A-Za-z0-9-]{0,31})?(?:\/[a-z]+|\/reviews\/[A-Za-z0-9.-]{1,64}(?:\/(?:diffs|comments))?|\/tasks\/[A-Za-z0-9.-]{1,64}|\/documents(?:\/(?!\.\.?(?:\/|$))[^/]+)+)?)?|board|list|progress|agents|timeline|reviews|new|workspaces|settings(?:\/(?:` +
    SETTINGS_SECTIONS.join('|') +
    String.raw`))?|help|all(?:\/projects)?)?\/?)?$`,
);

/** The sidebar's items (docs/sidebar-overhaul-design.md §1, ATM-751): each page belongs to one */
export const ITEMS = ['overview', 'inbox', 'tasks', 'timeline', 'reviews', 'documents', 'analysis'] as const;
export type Item = (typeof ITEMS)[number];
/** All projects' items: no Inbox or Documents (Hakan, CR-135) */
export const ALL_ITEMS: readonly Item[] = ['overview', 'tasks', 'timeline', 'reviews', 'analysis'];

const ITEM_OF: Record<string, Item> = {
  project: 'overview',
  projects: 'overview',
  inbox: 'inbox',
  kanban: 'tasks',
  tasks: 'tasks',
  board: 'tasks',
  list: 'tasks',
  graph: 'tasks',
  reviews: 'reviews',
  documents: 'documents',
  progress: 'analysis',
  agents: 'analysis',
  timeline: 'timeline',
};

/** The item the page `address` shows belongs to: a project's or All's page, by its view (a project without one, or one
 * it doesn't know, is on its Overview); none for the landing page (which shows All's or the one project's Overview, as
 * the projects listed decide: routes.ts `routeFor`) and the new tab */
export function itemOf(address: string): Item | null {
  const params = addressParams(address);
  const view = params.get('view') ?? '';
  if (params.has('project')) return ITEM_OF[view] ?? 'overview';
  if (params.has('overview')) return ITEM_OF[view] ?? 'overview';
  return null;
}

/** The Workspaces screen (ATM-844, docs/workspaces-sidebar-design.md §5.1): `/workspaces`, `?w=<id>` the workspace
 * selected, `?draft` a new, unsaved workspace, `&add` its Add project… open (ATM-846: the Workspaces menu's items),
 * `&delete` its deletion asked (ATM-843: the sidebar switcher's Delete workspace…), `&remove=<project>` that project's
 * removal asked (ATM-845: a project's right-click Remove from…); `?machine=<id>` a machine selected instead, in the
 * app (ATM-1042, docs/remote-projects-design.md §6) */
export function workspacesPage(at: {
  selected?: string;
  draft?: boolean;
  adding?: boolean;
  deleting?: boolean;
  removing?: string;
  machine?: string;
}): string {
  const query = new URLSearchParams();
  if (at.draft) query.set('draft', '');
  else if (at.machine) query.set('machine', at.machine);
  else if (at.selected) query.set('w', at.selected);
  const onWorkspace = !at.draft && !at.machine;
  if (at.adding && onWorkspace) query.set('add', '');
  if (at.deleting && onWorkspace) query.set('delete', '');
  if (at.removing && onWorkspace) query.set('remove', at.removing);
  const text = [...query].map(([key, value]) => (value === '' ? key : `${key}=${encodeURIComponent(value)}`)).join('&');
  return text ? `/workspaces?${text}` : '/workspaces';
}

/** Whether `address` is the Workspaces screen (`/workspaces`, ATM-844) */
export function namesWorkspaces(address: string): boolean {
  return addressParams(address).has(WORKSPACES);
}

/** The Workspaces screen's selection (`?w=`, `?draft`, `&add`, `&delete`, `&remove=`, or `?machine=`), as its address
 * names it */
export function workspacesOf(address: string): {
  selected: string | null;
  draft: boolean;
  adding: boolean;
  deleting: boolean;
  removing: string | null;
  machine: string | null;
} {
  const params = addressParams(address);
  const draft = params.has('draft');
  const machine = draft ? null : params.get('machine') || null;
  const onWorkspace = !draft && !machine;
  return {
    selected: onWorkspace ? params.get('w') || null : null,
    draft,
    adding: onWorkspace && params.has('add'),
    deleting: onWorkspace && params.has('delete'),
    removing: onWorkspace ? params.get('remove') || null : null,
    machine,
  };
}

/** The Settings page (`/settings`, ATM-964) on `section`; the first (Look) at `/settings` itself, the others at
 * `/settings/<section>` */
export function settingsPage(section: SettingsSection = 'look'): string {
  return section === 'look' ? `/${SETTINGS}` : `/${SETTINGS}/${section}`;
}

/** Whether `address` is the Settings page */
export function namesSettings(address: string): boolean {
  return addressParams(address).has(SETTINGS);
}

/** The section the Settings page `address` shows: the one its path names, else Look */
export function settingsSectionOf(address: string): SettingsSection {
  const section = addressParams(address).get(SETTINGS);
  return isSettingsSection(section) ? section : 'look';
}

/** The Help page (`/help`, ATM-964) on `topic` (a heading's slug of the Help text), or its first */
export function helpPage(topic: string | null = null): string {
  return topic ? `/${HELP}?topic=${encodeURIComponent(topic)}` : `/${HELP}`;
}

/** Whether `address` is the Help page */
export function namesHelp(address: string): boolean {
  return addressParams(address).has(HELP);
}

/** The topic the Help page `address` shows (`?topic=`), if it names one */
export function helpTopicOf(address: string): string | null {
  return addressParams(address).get('topic') || null;
}

/** Whether `address` is the app's new tab (`/new`) */
export function namesNewTab(address: string): boolean {
  return addressParams(address).has(NEW_TAB);
}

/** The review a review's page shows (/projects/<id>/reviews/<CR>), its sub-tab (the path's end, ATM-697), and the view
 * of it its query names: the round, the round against, the file, the comment in view (`?comment=c12`, never a `#`
 * anchor: the app's links refuse fragments) */
export interface ReviewAddress {
  review: string | null;
  section: ReviewSection;
  round: number | null;
  against: number | null;
  file: string | null;
  comment: string | null;
  /** An unsaved live view's base (ATM-628, `reviews/live?base=…`): the commit its working copy is shown against */
  base: string | null;
}

/** The review address of an unsaved live view (ATM-628): the working copy, nothing stored until its first comment */
export const UNSAVED_LIVE = 'live';

const roundParam = (value: string | null) => {
  const n = Number(value);
  return value && Number.isInteger(n) && n > 0 ? n : null;
};

export function reviewOf(address: string): ReviewAddress {
  const params = addressParams(address);
  const review = params.get('view') === REVIEWS ? params.get('review') : null;
  const section = params.get('section');
  return {
    review,
    section: review && isSection(section) ? section : 'overview',
    round: review ? roundParam(params.get('round')) : null,
    against: review ? roundParam(params.get('against')) : null,
    file: review ? params.get('file') : null,
    comment: review ? params.get('comment') || null : null,
    base: review === UNSAVED_LIVE ? params.get('base') || null : null,
  };
}

/** `address` showing `at` on its project's reviews tab: a review (and its sub-tab, its round, the round against, the
 * file, the comment in view), or the list (`review` null, the list's filter kept) */
export function withReview(address: string, at: Partial<ReviewAddress> & { review: string | null }): string {
  const params = addressParams(address);
  params.set('view', REVIEWS);
  for (const key of ['review', 'section', 'round', 'against', 'file', 'comment', 'base'] as const) params.delete(key);
  if (at.review) {
    if (at.review === UNSAVED_LIVE && at.base) params.set('base', at.base);
    for (const key of LIST_KEYS) params.delete(key);
    params.set('review', at.review);
    if (at.section && at.section !== 'overview') params.set('section', at.section);
    if (at.round) params.set('round', String(at.round));
    if (at.against) params.set('against', String(at.against));
    if (at.file) params.set('file', at.file);
    if (at.comment) params.set('comment', at.comment);
  }
  return formatAddress(params);
}

/** What the Reviews list lists by, in its address (ATM-697): `?q=…&status=waiting,live&author=…&reviewer=…&tasks=…
 * &branch=…` (`tasks`, as `task` is a task's details over the page) */
export interface ReviewListAddress {
  q: string;
  status: string[];
  author: string;
  reviewer: string;
  task: string;
  branch: string;
}

const LIST_PARAMS = {
  q: 'q',
  status: 'status',
  author: 'author',
  reviewer: 'reviewer',
  task: 'tasks',
  branch: 'branch',
};
const LIST_KEYS = Object.values(LIST_PARAMS);

/** The Reviews list's filter and search `address` names; none when it names none (the list opens with the one kept) */
export function reviewListOf(address: string): ReviewListAddress | null {
  const params = addressParams(address);
  if (params.get('view') !== REVIEWS || params.has('review') || !LIST_KEYS.some((k) => params.has(k))) return null;
  const text = (key: string) => params.get(key) ?? '';
  return {
    q: text(LIST_PARAMS.q),
    status: text(LIST_PARAMS.status).split(',').filter(Boolean),
    author: text(LIST_PARAMS.author),
    reviewer: text(LIST_PARAMS.reviewer),
    task: text(LIST_PARAMS.task),
    branch: text(LIST_PARAMS.branch),
  };
}

/** `address` (the Reviews list's) listing by `query`: each field given in the query, the empty ones left out */
export function withReviewList(address: string, query: ReviewListAddress): string {
  const params = addressParams(address);
  for (const key of LIST_KEYS) params.delete(key);
  for (const [field, key] of Object.entries(LIST_PARAMS) as [keyof ReviewListAddress, string][]) {
    const value = field === 'status' ? query.status.join(',') : query[field];
    if (value) params.set(key, value);
  }
  return formatAddress(params);
}

/** All reviews' project filter (ATM-757, docs/sidebar-overhaul-design.md §2.5): the projects `?projects=atm,compmd`
 * names, those among `known` in its order; none (every project) when it names none of them */
export function reviewProjectsOf(address: string, known: readonly string[]): string[] {
  const named = new Set(
    (addressParams(address).get('projects') ?? '')
      .split(',')
      .map((id) => id.trim())
      .filter(Boolean),
  );
  return known.filter((id) => named.has(id));
}

/** `address` (All reviews') narrowed to `projects`; none is every project, and no parameter */
export function withReviewProjects(address: string, projects: readonly string[]): string {
  const params = addressParams(address);
  params.delete('projects');
  if (projects.length) params.set('projects', projects.join(','));
  return formatAddress(params);
}

/** The projects the Omniboard leaves out (ATM-796): those `?hide=atm,compmd` names, among `known` in its order; `null`
 * when the address doesn't say (the remembered choice applies) */
export function boardHiddenOf(address: string, known: readonly string[]): string[] | null {
  const hide = addressParams(address).get('hide');
  if (hide === null) return null;
  const named = new Set(
    hide
      .split(',')
      .map((id) => id.trim())
      .filter(Boolean),
  );
  return known.filter((id) => named.has(id));
}

/** `address` (the Omniboard's) leaving out `hidden`; none left out is no parameter */
export function withBoardHidden(address: string, hidden: readonly string[]): string {
  const params = addressParams(address);
  params.delete('hide');
  if (hidden.length) params.set('hide', hidden.join(','));
  return formatAddress(params);
}

/** The page of review `review` of `project`, in the workspace `address` is in, with nothing else open over it (a task's
 * details or a document: ATM-585, a task linking to its review) */
export function reviewPageOf(address: string, project: string, review: string): string {
  const params = new URLSearchParams();
  const workspace = addressParams(address).get('workspace');
  if (workspace) params.set('workspace', workspace);
  params.set('project', project);
  params.set('view', REVIEWS);
  params.set('review', review);
  return formatAddress(params);
}

/** The task whose own page `address` is (`/projects/<id>/tasks/<key>`, ATM-805): its key (or ID) as the path has it,
 * else none */
export function taskPageOf(address: string): string | null {
  const params = addressParams(address);
  return params.has('project') && params.get('view') === TASKS ? params.get('taskpage') || null : null;
}

/** The page of task `key` of `project`, in the workspace `address` is in, with nothing else open over it */
export function taskPageAddress(address: string, project: string, key: string): string {
  const params = new URLSearchParams();
  const workspace = addressParams(address).get('workspace');
  if (workspace) params.set('workspace', workspace);
  params.set('project', project);
  params.set('view', TASKS);
  params.set('taskpage', key);
  return formatAddress(params);
}

const OVER_KEYS = ['task', 'doc', 'sprint'];

/** Whether two addresses show the same thing (ATM-1118): the same page (its path; a review's sub-tab, the page's own
 * view of it, aside) and the same task, document and sprint open over it, whatever the query's order; the rest of the
 * query (filters, the view's state) aside */
export function sameAddress(a: string, b: string): boolean {
  const shows = (address: string) => {
    const params = addressParams(address);
    return [...PATH_KEYS.filter((k) => k !== 'section'), ...OVER_KEYS]
      .map((k) => (params.has(k) ? `${k}=${params.getAll(k).join('\n')}` : ''))
      .join('\0');
  };
  return shows(a) === shows(b);
}

/** The workspace an address is in: its `/w/<w>`, else `default` */
export function workspaceOf(address: string): string {
  return addressParams(address).get('workspace') || DEFAULT_WORKSPACE;
}

/** `address` in workspace `id`: the same page and query (the project and task cleared, as they are another
 * workspace's) */
export function withWorkspace(address: string, id: string): string {
  const params = addressParams(address);
  if (workspaceOf(address) !== id) {
    params.delete('project');
    params.delete('task');
    params.delete('doc');
    params.delete('sprint');
    if (!params.has('overview')) params.delete('view');
  }
  params.delete('workspace');
  if (id !== DEFAULT_WORKSPACE) params.set('workspace', id);
  return formatAddress(params);
}

/** What a page shows its views of: a project, or All projects */
export type Scope = { kind: 'project'; id: string } | { kind: 'all' };

/** What an item's page shows: a task, a review or a document */
export type PageItem =
  { kind: 'task'; key: string } | { kind: 'review'; id: string } | { kind: 'document'; path: string };

/** A page outside the zoom shell's levels */
export type OtherPage = 'settings' | 'help' | 'new';

/** Where a page is among the zoom shell's levels (docs/zoom-shell-design.md §2), as its address says: the Workspaces
 * page, a workspace's (its All Projects' Overview, and the landing page), a project's or All projects' level, a view, an
 * item, or a page outside them */
export type Place =
  | { level: 'workspaces' }
  | { level: 'workspace'; workspace: string }
  | { level: 'project'; workspace: string; scope: Scope }
  | { level: 'view'; workspace: string; scope: Scope; view: string }
  | { level: 'item'; workspace: string; project: string; item: PageItem }
  | { level: 'page'; page: OtherPage };

export function placeOf(address: string): Place {
  const { workspace, page } = locate(address);
  const at = workspace ?? DEFAULT_WORKSPACE;
  if (!page) return { level: 'workspace', workspace: at };
  const route = ROUTES[page.route] as Route<BaseRoute>;
  return route.place(page.values as RouteParams<BaseRoute>, at);
}

/** The address of `place`: the page alone, nothing open over it */
export function placeAddress(place: Place): string {
  switch (place.level) {
    case 'workspaces':
      return pathOf(DEFAULT_WORKSPACE, '/workspaces', {});
    case 'page':
      return place.page === 'settings'
        ? pathOf(DEFAULT_WORKSPACE, '/settings/[[section=settings]]', {})
        : pathOf(DEFAULT_WORKSPACE, place.page === 'help' ? '/help' : '/new', {});
    case 'workspace':
      return pathOf(place.workspace, '/projects', {});
    case 'project':
      return place.scope.kind === 'all'
        ? pathOf(place.workspace, '/all', {})
        : pathOf(place.workspace, '/projects/[id]', { id: place.scope.id });
    case 'view':
      if (place.scope.kind === 'all' && place.view === PROJECTS) return pathOf(place.workspace, '/all/projects', {});
      return place.scope.kind === 'all'
        ? pathOf(place.workspace, '/[tab=overview]', { tab: place.view })
        : pathOf(place.workspace, '/projects/[id]/[tab=view]', { id: place.scope.id, tab: place.view });
    case 'item': {
      const { workspace, project: id, item } = place;
      if (item.kind === 'task') return pathOf(workspace, '/projects/[id]/tasks/[task]', { id, task: item.key });
      if (item.kind === 'review') return pathOf(workspace, '/projects/[id]/reviews/[review]', { id, review: item.id });
      return pathOf(workspace, '/projects/[id]/documents/[...path]', { id, path: item.path });
    }
  }
}

export function isPagePath(pathname: string): boolean {
  return PAGE_PATH.test(pathname);
}

/** The parameters of an old `#…` link (`#project=x&view=list&doc=…`), or null for a hash that isn't one (a heading's
 * anchor, nothing) */
export function legacyParams(hash: string): URLSearchParams | null {
  const params = new URLSearchParams(hash.replace(/^#/, ''));
  const project = params.get('project');
  if (project === '.' || project === '..') params.delete('project');
  return [...params.keys()].some((key) => LEGACY_KEYS.includes(key)) ? params : null;
}

/** The address a location shows, as the dashboard writes it: an old `#…` link's, or the path and query's own */
export function addressOf(location: { pathname: string; search: string; hash: string }): string {
  const legacy = legacyParams(location.hash);
  return formatAddress(legacy ?? addressParams(location.pathname + location.search));
}
