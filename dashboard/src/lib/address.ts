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
/** The Settings page's sections (docs/settings-page-design.md §3), in the order its list has them */
export const SETTINGS_SECTIONS = [
  'look',
  'documents',
  'tabs',
  'sidebar',
  'features',
  'keys',
  'general',
  'about',
] as const;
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
];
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

/** An address's parameters: `/projects/demo/list?sprint=a` → project=demo, view=list, sprint=a. A path the dashboard
 * has no page for names none (the landing page). */
export function addressParams(address: string): URLSearchParams {
  const q = address.indexOf('?');
  const path = (q >= 0 ? address.slice(0, q) : address).split('#')[0];
  const query = q >= 0 ? address.slice(q + 1).split('#')[0] : '';
  const params = new URLSearchParams();
  const decoded = path.split('/').filter(Boolean).map(decode);
  const usable = decoded.every((s): s is string => s !== null && s !== '' && s !== '.' && s !== '..');
  let segments: string[] = usable ? (decoded as string[]) : [];
  if (usable && segments[0] === 'w' && segments[1]) {
    if (segments[1] !== DEFAULT_WORKSPACE) params.set('workspace', segments[1]);
    segments = segments.slice(2);
  }
  if (usable) {
    const [first, id, tab, ...rest] = segments;
    if (first === PROJECTS && id === undefined) {
      params.set('overview', '');
      params.set('view', PROJECTS);
    } else if (first === PROJECTS && rest.length === 0) {
      params.set('project', id);
      if (tab !== undefined) params.set('view', tab);
    } else if (first === PROJECTS && tab === TASKS && rest.length === 1) {
      params.set('project', id);
      params.set('view', TASKS);
      params.set('taskpage', rest[0]);
    } else if (first === PROJECTS && tab === DOCUMENTS && rest.length > 0) {
      params.set('project', id);
      params.set('view', DOCUMENTS);
      params.set('docpage', rest.join('/'));
    } else if (
      first === PROJECTS &&
      tab === REVIEWS &&
      (rest.length === 1 || (rest.length === 2 && isSection(rest[1]) && rest[1] !== 'overview'))
    ) {
      params.set('project', id);
      params.set('view', REVIEWS);
      params.set('review', rest[0]);
      if (rest[1]) params.set('section', rest[1]);
    } else if (segments.length === 1 && isOverviewPath(first)) {
      params.set('overview', '');
      params.set('view', first);
    } else if (segments.length === 1 && first === NEW_TAB) {
      params.set(NEW_TAB, '');
    } else if (segments.length === 1 && first === WORKSPACES) {
      params.set(WORKSPACES, '');
    } else if (first === SETTINGS && (segments.length === 1 || (segments.length === 2 && isSettingsSection(id)))) {
      params.set(SETTINGS, segments.length === 2 && id !== 'look' ? id : '');
    } else if (segments.length === 1 && first === HELP) {
      params.set(HELP, '');
    } else if (segments.length === 1 && first === ALL_LEVEL) {
      params.set(ALL_LEVEL, '');
    }
  }
  for (const [key, value] of new URLSearchParams(query)) {
    if (key === 'view' ? !params.has('project') && !params.has('overview') : !PATH_KEYS.includes(key))
      params.append(key, value);
  }
  return params;
}

/** The address for `params`: the page as a path, the rest as the query, a flag without "=" (`?about`). Slashes,
 * colons and commas stay readable (`?doc=docs/x.md:L40`, `?sprint=Library,%20gallery`). */
export function formatAddress(params: URLSearchParams): string {
  const view = params.get('view');
  const project = params.get('project');
  const workspace = params.get('workspace');
  const prefix = workspace && workspace !== DEFAULT_WORKSPACE ? `/w/${encodeURIComponent(workspace)}` : '';
  let path = prefix || '/';
  let pathView = false;
  const review = view === REVIEWS ? params.get('review') : null;
  const section = review ? params.get('section') : null;
  const taskPage = view === TASKS ? params.get('taskpage') : null;
  const docPage = view === DOCUMENTS ? params.get('docpage') : null;
  if (project) {
    path =
      `${prefix}/${PROJECTS}/${REMOTE_PROJECT.test(project) ? encodeURIComponent(project).replace('%40', '@') : encodeURIComponent(project)}` +
      (view ? `/${encodeURIComponent(view)}` : '') +
      (review ? `/${encodeURIComponent(review)}` : '') +
      (isSection(section) && section !== 'overview' ? `/${section}` : '') +
      (taskPage ? `/${encodeURIComponent(taskPage)}` : '') +
      (docPage
        ? docPage
            .split('/')
            .map((s) => `/${encodeURIComponent(s).replace(/%3A/g, ':')}`)
            .join('')
        : '');
    pathView = true;
  } else if (params.has('overview')) {
    path = `${prefix}/` + (view && isOverviewPath(view) ? view : PROJECTS);
    pathView = true;
  } else if (params.has(NEW_TAB)) {
    path = `${prefix}/${NEW_TAB}`;
  } else if (params.has(WORKSPACES)) {
    path = `${prefix}/${WORKSPACES}`;
  } else if (params.has(SETTINGS)) {
    const section = params.get(SETTINGS);
    path = `${prefix}/${SETTINGS}` + (isSettingsSection(section) && section !== 'look' ? `/${section}` : '');
  } else if (params.has(HELP)) {
    path = `${prefix}/${HELP}`;
  } else if (params.has(ALL_LEVEL)) {
    path = `${prefix}/${ALL_LEVEL}`;
  }
  const parts = [...params]
    .filter(
      ([key]) =>
        !(
          key === 'workspace' ||
          key === 'project' ||
          key === 'overview' ||
          key === NEW_TAB ||
          key === WORKSPACES ||
          key === SETTINGS ||
          key === HELP ||
          key === ALL_LEVEL ||
          (key === 'view' && pathView) ||
          key === 'review' ||
          key === 'section' ||
          key === 'taskpage' ||
          key === 'docpage'
        ),
    )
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
 * `/settings` (and `/settings/<section>`, one of `SETTINGS_SECTIONS`) and `/help` (ATM-964), each also under `/w/<w>`
 * (and `/w/<w>` itself). A remote project's `<id>` is `<id>@<machine>` (ATM-1040, docs/remote-projects-design.md §5.3),
 * its machine's ID as atm takes one: `@` nowhere else */
export const PAGE_PATH = new RegExp(
  String.raw`^(?:\/w\/[^/]+)?(?:\/(?:projects(?:\/[^/@]+(?:@[A-Za-z0-9][A-Za-z0-9-]{0,31})?(?:\/[a-z]+|\/reviews\/[A-Za-z0-9.-]{1,64}(?:\/(?:diffs|comments))?|\/tasks\/[A-Za-z0-9.-]{1,64}|\/documents(?:\/(?!\.\.?(?:\/|$))[^/]+)+)?)?|board|list|progress|agents|timeline|reviews|new|workspaces|settings(?:\/(?:` +
    SETTINGS_SECTIONS.join('|') +
    String.raw`))?|help)?\/?)?$`,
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
  const params = addressParams(address);
  const workspace = workspaceOf(address);
  const project = params.get('project');
  const view = params.get('view');
  if (params.has(WORKSPACES)) return { level: 'workspaces' };
  if (params.has(SETTINGS)) return { level: 'page', page: 'settings' };
  if (params.has(HELP)) return { level: 'page', page: 'help' };
  if (params.has(NEW_TAB)) return { level: 'page', page: 'new' };
  if (project) {
    const review = reviewOf(address).review;
    const task = taskPageOf(address);
    const doc = view === DOCUMENTS ? params.get('docpage') : null;
    const item: PageItem | null = review
      ? { kind: 'review', id: review }
      : task
        ? { kind: 'task', key: task }
        : doc
          ? { kind: 'document', path: doc }
          : null;
    if (item) return { level: 'item', workspace, project, item };
    const scope: Scope = { kind: 'project', id: project };
    return view ? { level: 'view', workspace, scope, view } : { level: 'project', workspace, scope };
  }
  if (params.has(ALL_LEVEL)) return { level: 'project', workspace, scope: { kind: 'all' } };
  if (params.has('overview') && view !== PROJECTS && isOverviewTab(view))
    return { level: 'view', workspace, scope: { kind: 'all' }, view };
  return { level: 'workspace', workspace };
}

/** The address of `place`: the page alone, nothing open over it */
export function placeAddress(place: Place): string {
  if (place.level === 'workspaces') return workspacesPage({});
  if (place.level === 'page')
    return place.page === 'settings' ? settingsPage() : place.page === 'help' ? helpPage() : `/${NEW_TAB}`;
  const params = new URLSearchParams();
  if (place.workspace !== DEFAULT_WORKSPACE) params.set('workspace', place.workspace);
  if (place.level === 'workspace') {
    params.set('overview', '');
    params.set('view', PROJECTS);
  } else if (place.level === 'item') {
    params.set('project', place.project);
    const { item } = place;
    if (item.kind === 'task') {
      params.set('view', TASKS);
      params.set('taskpage', item.key);
    } else if (item.kind === 'review') {
      params.set('view', REVIEWS);
      params.set('review', item.id);
    } else {
      params.set('view', DOCUMENTS);
      params.set('docpage', item.path);
    }
  } else if (place.scope.kind === 'project') {
    params.set('project', place.scope.id);
    if (place.level === 'view') params.set('view', place.view);
  } else if (place.level === 'view') {
    params.set('overview', '');
    params.set('view', place.view);
  } else {
    params.set(ALL_LEVEL, '');
  }
  return formatAddress(params);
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
