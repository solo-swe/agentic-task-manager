import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { DashboardState } from '../../src/lib/state.svelte';
import type { Collection } from '../../src/lib/collections';

const f = vi.hoisted(() => ({
  address: '/projects/p1/kanban',
  apiWorkspace: 'default',
  navigate: vi.fn(),
  forgetSavedViews: vi.fn(),
  loadWorkspaces: vi.fn(),
  loadProjects: vi.fn(),
  loadProject: vi.fn(),
  loadTasks: vi.fn(),
  loadClaims: vi.fn(),
  loadStats: vi.fn(),
  loadTally: vi.fn(),
  loadPlan: vi.fn(),
  loadProjectSources: vi.fn(),
  returnedMachines: vi.fn(),
  loadKanban: vi.fn(),
  loadGraphPage: vi.fn(),
  loadProgressPage: vi.fn(),
  seedGraph: vi.fn(),
  seedHistory: vi.fn(),
  askReviewEarly: vi.fn(),
  seed: vi.fn(),
  filterParamsOf: vi.fn(),
}));
vi.mock('../../src/lib/api/http', () => ({ browserFetch: vi.fn(), inApp: false }));
vi.mock('../../src/lib/api/remote', () => ({ listRemoteProjects: vi.fn(), setRemoteHomes: vi.fn() }));
vi.mock('../../src/lib/api/workspace', () => ({
  DEFAULT_WORKSPACE: 'default',
  apiWorkspace: () => f.apiWorkspace,
  setApiWorkspace: (id: string) => (f.apiWorkspace = id),
}));
vi.mock('../../src/lib/navigation', () => ({
  currentAddress: () => f.address,
  currentTab: () => 'kanban',
  navigate: f.navigate,
}));
vi.mock('../../src/lib/view-store', () => ({
  forgetSavedViews: f.forgetSavedViews,
  projectKey: () => 'p1:kanban',
  readView: () => ({ filters: { sprint: [':active'] }, query: '' }),
}));
vi.mock('../../src/lib/filter-params', () => ({ filterParamsOf: f.filterParamsOf }));
vi.mock('../../src/lib/tasks/list-source.svelte', () => ({ listSource: { seed: f.seed } }));
vi.mock('../../src/lib/tasks/shown-list', () => ({ shownListQuery: () => new URLSearchParams('sprint=S2') }));
vi.mock('../../src/lib/kanban', () => ({ seededColumns: () => new Map([['board::todo', 'seeded']]) }));
vi.mock('../../src/lib/tasks/list-query', () => ({
  kanbanQuery: ({ filters }: { filters: { sprint: Iterable<string> } }) =>
    new URLSearchParams({ sprint: [...filters.sprint][0] }),
}));
vi.mock('../../src/lib/kept-projects', () => ({ keepProjects: vi.fn(), keptProjects: () => null }));
vi.mock('../../src/lib/load', () => ({
  loadWorkspaces: f.loadWorkspaces,
  loadProjects: f.loadProjects,
  loadProject: f.loadProject,
  loadTasks: f.loadTasks,
  loadKanban: f.loadKanban,
  loadGraphPage: f.loadGraphPage,
  loadProgressPage: f.loadProgressPage,
}));
vi.mock('../../src/lib/graph/graph-source.svelte', () => ({ graphSource: { seed: f.seedGraph } }));
vi.mock('../../src/lib/review-data', () => ({ askReviewEarly: f.askReviewEarly }));
vi.mock('../../src/lib/progress/history-source.svelte', () => ({ projectHistory: { seed: f.seedHistory } }));
vi.mock('../../src/lib/claims', () => ({ loadClaims: f.loadClaims }));
vi.mock('../../src/lib/stats', () => ({ loadStats: f.loadStats }));
vi.mock('../../src/lib/tally', () => ({ loadTally: f.loadTally }));
vi.mock('../../src/lib/plan', () => ({ loadPlan: f.loadPlan }));
vi.mock('../../src/lib/overview-data', () => ({ loadProjectSources: f.loadProjectSources }));
vi.mock('../../src/lib/remote-projects', () => ({
  remoteEntries: vi.fn(),
  remoteSources: vi.fn(),
  sourceKey: vi.fn(),
  returnedMachines: f.returnedMachines,
}));

const { PageLoader } = await import('../../src/lib/page-loader.svelte');
const { browserFetch: FETCH } = await import('../../src/lib/api/http');

const LOADED = { projectName: 'P1' };
const CLAIMS = new Map();
const TALLY = { working: { tasks: 0 } };
const PLAN = { sprints: { sprints: [{ id: 'S1' }], backlog: 2 }, releases: [{ id: '1.0' }] };

function fakePage() {
  return {
    projectId: 'p1' as string | null,
    collection: 'tasks' as Collection,
    viewsFit: 'compatible' as string,
    workspace: 'default',
    workspaces: [] as unknown[],
    projectsLoaded: false,
    route: { page: 'project', id: 'p1' } as { page: string; id?: string },
    peeking: false,
    absent: [],
    present: [],
    projects: [] as unknown[],
    remote: [] as unknown[],
    listedIn: null as string | null,
    projectSources: [] as unknown[],
    projectSourcesLoaded: false,
    stats: null as unknown,
    loadedAt: 0,
    updates: { checkServerBuild: vi.fn(), checkAppUpdate: vi.fn() },
    keptKey: (id: string) => `default/${id}`,
    showRoute: vi.fn(function (this: { projectsLoaded: boolean; route: { page: string; id?: string } }) {
      this.projectsLoaded = true;
      return this.route.page === 'project' ? (this.route.id ?? null) : null;
    }),
    showProjectData: vi.fn(),
    showPeeked: vi.fn(),
    showLoaded: vi.fn(),
  };
}
type FakePage = ReturnType<typeof fakePage>;
let page: FakePage;
const loaderOf = (p: FakePage) => new PageLoader(p as unknown as DashboardState);

beforeEach(() => {
  vi.useRealTimers();
  f.address = '/projects/p1/kanban';
  f.apiWorkspace = 'default';
  for (const fn of Object.values(f)) if (typeof fn === 'function' && 'mockReset' in fn) fn.mockReset();
  f.loadWorkspaces.mockResolvedValue({ workspaces: [{ id: 'default', projects: 1 }], recent: 'default' });
  f.loadProjects.mockResolvedValue({
    unchanged: false,
    projects: [{ id: 'p1', name: 'P1' }],
    remote: [],
    validators: { etag: 'list-1' },
    listed: [],
    remoteListed: [],
  });
  f.loadProject.mockResolvedValue({ unchanged: false, loaded: LOADED, validators: { etag: 'tasks-1' } });
  f.loadClaims.mockResolvedValue(CLAIMS);
  f.loadStats.mockResolvedValue({ total: 1 });
  f.loadTally.mockResolvedValue(TALLY);
  f.loadPlan.mockResolvedValue(PLAN);
  f.loadProjectSources.mockResolvedValue([{ project: { id: 'p1' } }]);
  page = fakePage();
});

describe('PageLoader', () => {
  it('a project page’s first load: the workspaces, the list, then the project’s answer handed to the page', async () => {
    const loader = loaderOf(page);
    await loader.load();
    expect(f.forgetSavedViews).toHaveBeenCalledOnce();
    expect(page.workspaces).toEqual([{ id: 'default', projects: 1 }]);
    expect(page.projects).toEqual([{ id: 'p1', name: 'P1' }]);
    expect(page.listedIn).toBe('default');
    expect(page.showLoaded).toHaveBeenCalledWith('p1', {
      loaded: { ...LOADED, ...PLAN },
      claims: CLAIMS,
      tally: TALLY,
    });
    expect(f.loadProject).toHaveBeenCalledWith('p1', expect.anything(), undefined, 'tasks');
    expect(f.loadPlan).toHaveBeenCalledWith('p1');
    expect(f.loadTally).toHaveBeenCalledWith('p1', 'tasks');
    expect(page.showProjectData).toHaveBeenCalledOnce();
    expect(page.updates.checkServerBuild).toHaveBeenCalled();
    expect(loader.loadError).toBeNull();
    await vi.waitFor(() => expect(page.stats).toEqual({ total: 1 }));
  });

  it('the next load asks with the last answers’ validators, and an unchanged answer hands nothing new', async () => {
    const loader = loaderOf(page);
    await loader.load();
    expect(loader.reloadedAt).toBe(0);
    f.loadProject.mockResolvedValue({ unchanged: true });
    f.loadProjects.mockResolvedValue({ unchanged: true });
    const before = Date.now();
    await loader.reload();
    expect(loader.reloadedAt).toBeGreaterThanOrEqual(before);
    expect(f.loadProjects).toHaveBeenLastCalledWith(expect.anything(), { etag: 'list-1' });
    expect(f.loadProject).toHaveBeenLastCalledWith('p1', expect.anything(), { etag: 'tasks-1' }, 'tasks');
    expect(page.showLoaded).toHaveBeenLastCalledWith('p1', { loaded: null, claims: CLAIMS, tally: TALLY });
    expect(f.forgetSavedViews).toHaveBeenCalledOnce();
    expect(f.loadPlan).toHaveBeenCalledOnce();
  });

  it('a review’s page reads its project once: a reload reads the list, not the project again (ATM-1358)', async () => {
    f.address = '/projects/p1/reviews/CR-1';
    const reviewing = { ...page, loaded: false };
    const loader = loaderOf(reviewing);
    await loader.load();
    expect(f.loadProject).toHaveBeenCalledOnce();
    reviewing.loaded = true;
    await loader.reload();
    expect(f.loadProjects).toHaveBeenCalledTimes(2);
    expect(f.loadProject).toHaveBeenCalledOnce();
    expect(f.loadStats).toHaveBeenCalledOnce();
    expect(reviewing.showLoaded).toHaveBeenCalledOnce();
    f.address = '/projects/p1/kanban';
    await loader.reload();
    expect(f.loadProject).toHaveBeenCalledTimes(2);
  });

  it('a review’s address asks for its page at once, before the projects answer; only the first load (ATM-1403)', async () => {
    f.address = '/projects/p1/reviews/CR-1?round=2&against=1';
    f.loadWorkspaces.mockReturnValue(new Promise(() => {}));
    void loaderOf(page).load();
    expect(f.askReviewEarly).toHaveBeenCalledWith('p1', 'CR-1', 2, 1);
  });

  it('no early ask for an unsaved live view, another workspace’s address, or once the projects are in', async () => {
    f.loadWorkspaces.mockReturnValue(new Promise(() => {}));
    for (const address of ['/projects/p1/reviews/live', '/w/work/projects/p1/reviews/CR-1', '/projects/p1/kanban']) {
      f.address = address;
      void loaderOf(page).load();
    }
    f.address = '/projects/p1/reviews/CR-1';
    void loaderOf({ ...page, projectsLoaded: true }).load();
    expect(f.askReviewEarly).not.toHaveBeenCalled();
  });

  it('the inbox has no sprints or releases to ask for; a failing plan fails the load', async () => {
    page.collection = 'inbox';
    await loaderOf(page).load();
    expect(f.loadPlan).not.toHaveBeenCalled();
    expect(page.showLoaded).toHaveBeenCalledWith('p1', { loaded: LOADED, claims: CLAIMS, tally: TALLY });
    page = fakePage();
    f.loadPlan.mockRejectedValue(new Error('HTTP 500'));
    const loader = loaderOf(page);
    await loader.load();
    expect(page.showLoaded).not.toHaveBeenCalled();
    expect(loader.loadError).toBe('HTTP 500');
  });

  it('a remote atm not known to speak this page’s API is asked the whole answer: an older one refuses a page of none', async () => {
    page.viewsFit = 'unknown';
    f.loadTasks.mockResolvedValue({ unchanged: false, loaded: LOADED, validators: { etag: 'whole' } });
    await loaderOf(page).load();
    expect(f.loadTasks).toHaveBeenCalledWith('p1', expect.anything(), undefined, 'tasks');
    expect(f.loadProject).not.toHaveBeenCalled();
    expect(f.loadPlan).not.toHaveBeenCalled();
    expect(page.showLoaded).toHaveBeenCalledWith('p1', { loaded: LOADED, claims: CLAIMS, tally: TALLY });
  });

  it('the tally failing hands none, so the page keeps the last (logged)', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    f.loadTally.mockRejectedValue(new Error('HTTP 500'));
    await loaderOf(page).load();
    expect(page.showLoaded).toHaveBeenCalledWith('p1', expect.objectContaining({ tally: null }));
    expect(logged).toHaveBeenCalledWith('Loading the tally failed:', expect.any(Error));
    logged.mockRestore();
  });

  it('a project forgotten is asked in full; one resumed with its kept validators; the shown one’s are given back', async () => {
    const loader = loaderOf(page);
    await loader.load();
    expect(loader.projectValidators()).toEqual({ validators: { etag: 'tasks-1' } });
    loader.forgetProject();
    expect(loader.projectValidators()).toEqual({ validators: undefined });
    loader.resumeProject({ validators: { etag: 'kept' } });
    await loader.reload();
    expect(f.loadProject).toHaveBeenLastCalledWith('p1', expect.anything(), { etag: 'kept' }, 'tasks');
  });

  it('a first load that fails says why; a reload that fails keeps the page and logs it', async () => {
    const loader = loaderOf(page);
    f.loadWorkspaces.mockRejectedValue(new Error('HTTP 500'));
    await loader.load();
    expect(loader.loadError).toBe('HTTP 500');
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    loader.forgetProject();
    await loader.reload();
    expect(loader.loadError).toBeNull();
    expect(error).toHaveBeenCalledWith('Reload failed:', expect.any(Error));
    error.mockRestore();
  });

  it('an answer for a project no longer shown is not handed to the page', async () => {
    const loader = loaderOf(page);
    let answer!: (v: unknown) => void;
    f.loadProject.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const loading = loader.load();
    await vi.waitFor(() => expect(f.loadProject).toHaveBeenCalled());
    page.projectId = 'p2';
    answer({ unchanged: false, loaded: LOADED, validators: { etag: 'late' } });
    await loading;
    expect(page.showLoaded).not.toHaveBeenCalled();
  });

  it('a tick while a load is out waits for it, and is done once, whatever the ticks', async () => {
    const loader = loaderOf(page);
    let answer!: (v: unknown) => void;
    f.loadWorkspaces.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    const loading = loader.load();
    loader.poll();
    loader.poll();
    expect(f.loadWorkspaces).toHaveBeenCalledOnce();
    answer({ workspaces: [], recent: 'default' });
    await loading;
    await vi.waitFor(() => expect(f.loadWorkspaces).toHaveBeenCalledTimes(2));
  });

  it('the overview: every project’s sources, and the clock moved', async () => {
    page.route = { page: 'overview' };
    f.address = '/overview';
    const loader = loaderOf(page);
    await loader.load();
    expect(page.projectSources).toEqual([{ project: { id: 'p1' } }]);
    expect(page.projectSourcesLoaded).toBe(true);
    expect(page.loadedAt).toBeGreaterThan(0);
    expect(page.showLoaded).not.toHaveBeenCalled();
  });

  it('a task opened on the Omniboard: its project’s answer handed over, then its details', async () => {
    const loader = loaderOf(page);
    await loader.peek('p1');
    expect(page.showLoaded).toHaveBeenCalledWith('p1', expect.anything());
    expect(page.showPeeked).toHaveBeenCalledOnce();
  });

  it.each([
    ['on the overview, a machine back', 'overview', ['box'], 1],
    ['on the overview, none back', 'overview', [], 0],
    ['on a project', 'project', ['box'], 0],
  ])('machines changed %s: reloads %s', async (_, where, back, reloads) => {
    page.route = { page: where, id: 'p1' };
    f.returnedMachines.mockReturnValue(back);
    await loaderOf(page).machinesChanged([]);
    expect(f.loadWorkspaces).toHaveBeenCalledTimes(reloads);
  });

  it('another workspace in the address: its own list, the last one’s forgotten', async () => {
    const loader = loaderOf(page);
    await loader.load();
    f.address = '/w/work/projects/p1/kanban';
    await loader.reload();
    expect(f.apiWorkspace).toBe('work');
    expect(page.workspace).toBe('work');
    expect(f.loadProjects).toHaveBeenLastCalledWith(expect.anything(), undefined);
  });

  it('the landing page opens the workspace last opened; a named page does not', async () => {
    f.address = '/';
    f.loadWorkspaces.mockResolvedValue({ workspaces: [], recent: 'work' });
    page.route = { page: 'overview' };
    await loaderOf(page).load();
    expect(f.navigate).toHaveBeenCalledWith(expect.stringContaining('work'), { replace: true });
  });

  it('the workspaces read again on their own', async () => {
    page.projectsLoaded = true;
    await loaderOf(page).reloadWorkspaces();
    expect(page.workspaces).toEqual([{ id: 'default', projects: 1 }]);
    expect(f.navigate).not.toHaveBeenCalled();
  });
});

describe('what the Kanban tab’s answer leaves out, asked by the tabs that show it (ATM-1352)', () => {
  type ProgressPage = FakePage & { releases: unknown[] };
  const shown = () => Object.assign(fakePage(), { releases: [] as unknown[] }) as ProgressPage;

  it('the release notes: the releases route’s releases, for the project still shown', async () => {
    const p = shown();
    await loaderOf(p).loadReleaseNotes();
    expect(f.loadPlan).toHaveBeenCalledWith('p1');
    expect(p.releases).toEqual([{ id: '1.0' }]);
    let answer: (v: unknown) => void = () => {};
    f.loadPlan.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const loading = loaderOf(p).loadReleaseNotes();
    p.projectId = 'p2';
    answer({ releases: [{ id: 'stale' }] });
    await loading;
    expect(p.releases).toEqual([{ id: '1.0' }]);
  });

  it('the time histogram: the stats route’s stats, for the project still shown', async () => {
    const p = shown();
    await loaderOf(p).loadHistogram();
    expect(f.loadStats).toHaveBeenCalledWith('p1');
    expect(p.stats).toEqual({ total: 1 });
    let answer: (v: unknown) => void = () => {};
    f.loadStats.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const loading = loaderOf(p).loadHistogram();
    p.projectId = 'p2';
    answer({ total: 9 });
    await loading;
    expect(p.stats).toEqual({ total: 1 });
  });

  it('a failure is logged and keeps what is shown; no project shown asks nothing', async () => {
    const failed = vi.spyOn(console, 'error').mockImplementation(() => {});
    const p = Object.assign(shown(), { releases: [{ id: 'kept' }], stats: { total: 3 } });
    f.loadPlan.mockRejectedValue(new Error('HTTP 500'));
    f.loadStats.mockRejectedValue(new Error('HTTP 500'));
    await loaderOf(p).loadReleaseNotes();
    await loaderOf(p).loadHistogram();
    expect([p.releases, p.stats]).toEqual([[{ id: 'kept' }], { total: 3 }]);
    expect(failed).toHaveBeenCalledTimes(2);
    failed.mockRestore();
    f.loadPlan.mockClear();
    f.loadStats.mockClear();
    const none = Object.assign(shown(), { projectId: null });
    await loaderOf(none).loadReleaseNotes();
    await loaderOf(none).loadHistogram();
    expect(f.loadPlan).not.toHaveBeenCalled();
    expect(f.loadStats).not.toHaveBeenCalled();
  });
});

describe('PageLoader on the Kanban tab (ATM-1352)', () => {
  const KANBAN = {
    loaded: LOADED,
    claims: CLAIMS,
    tally: TALLY,
    facets: { working: { tasks: 1 } },
    stats: { total: 2 },
    sync: null,
    columns: [{ statuses: ['todo'], page: { tasks: [], total: 0 } }],
  };
  type KanbanPage = FakePage & {
    tab: string;
    includeArchived: boolean;
    loaded: boolean;
    view: { filters: { sprint: Set<string> }; query: string };
    meta: null;
    vocab: unknown;
    dataVersion: number;
    sync: unknown;
  };
  let kanban: KanbanPage;

  beforeEach(() => {
    f.loadKanban.mockResolvedValue(KANBAN);
    f.filterParamsOf.mockReturnValue(null);
    kanban = Object.assign(fakePage(), {
      tab: 'kanban',
      includeArchived: false,
      loaded: false,
      view: { filters: { sprint: new Set(['S1']) }, query: '' },
      meta: null,
      vocab: {},
      dataVersion: 3,
      sync: undefined as unknown,
    });
    kanban.showProjectData.mockImplementation(() => (kanban.loaded = true));
  });

  it('the tab is one request, its saved view’s filters asked first, the board seeded once the page shows', async () => {
    await loaderOf(kanban).load();
    expect(f.loadKanban).toHaveBeenCalledWith('p1', new URLSearchParams({ sprint: ':active' }), FETCH, undefined);
    for (const apart of [f.loadProject, f.loadTasks, f.loadTally, f.loadPlan, f.loadStats, f.loadClaims])
      expect(apart).not.toHaveBeenCalled();
    expect(kanban.showLoaded).toHaveBeenCalledWith('p1', { loaded: LOADED, claims: CLAIMS, tally: TALLY });
    expect([kanban.stats, kanban.sync]).toEqual([{ total: 2 }, null]);
    expect(f.seed).toHaveBeenCalledWith(
      { project: 'p1', query: new URLSearchParams('sprint=S2'), withArchive: false },
      3,
      KANBAN.facets,
      new Map([['board::todo', 'seeded']]),
    );
    expect(kanban.showProjectData.mock.invocationCallOrder[0]).toBeLessThan(f.seed.mock.invocationCallOrder[0]);
  });

  it('the first load asks the tab from the address at once, before the workspaces and the projects answer', () => {
    f.loadWorkspaces.mockReturnValue(new Promise(() => {}));
    void loaderOf(kanban).load();
    expect(f.loadKanban).toHaveBeenCalledWith('p1', new URLSearchParams({ sprint: ':active' }), FETCH, undefined);
  });

  it('once the list names that project, the page shows that answer, never asked again', async () => {
    await loaderOf(kanban).load();
    expect(f.loadKanban).toHaveBeenCalledOnce();
    expect(kanban.showLoaded).toHaveBeenCalledWith('p1', { loaded: LOADED, claims: CLAIMS, tally: TALLY });
  });

  it('an address in another workspace than the one asked, or naming no project, waits for the list', async () => {
    f.address = '/w/work/projects/p1/kanban';
    f.loadWorkspaces.mockReturnValue(new Promise(() => {}));
    void loaderOf(kanban).load();
    f.address = '/board';
    void loaderOf(Object.assign(fakePage(), kanban, { projectsLoaded: false })).load();
    expect(f.loadKanban).not.toHaveBeenCalled();
  });

  it('a reload asks with the filters shown, and an answer unchanged hands nothing new and seeds nothing', async () => {
    const loader = loaderOf(kanban);
    await loader.load();
    f.seed.mockClear();
    await loader.reload();
    expect(f.loadKanban).toHaveBeenLastCalledWith('p1', new URLSearchParams({ sprint: 'S1' }), FETCH, undefined);
    expect(kanban.showLoaded).toHaveBeenLastCalledWith('p1', { loaded: null, claims: CLAIMS, tally: TALLY });
    expect(f.seed).not.toHaveBeenCalled();
  });

  it('a reload of the same project and filters hands the last answer back, to ask only what changed since (ATM-1354)', async () => {
    const loader = loaderOf(kanban);
    await loader.load();
    await loader.reload();
    await loader.reload();
    expect(f.loadKanban).toHaveBeenLastCalledWith('p1', new URLSearchParams({ sprint: 'S1' }), FETCH, KANBAN);
    loader.forgetProject();
    await loader.reload();
    expect(f.loadKanban).toHaveBeenLastCalledWith('p1', new URLSearchParams({ sprint: 'S1' }), FETCH, undefined);
  });

  it('the route failing (an older atm, the app) asks the parts apart, and so does an address naming filters', async () => {
    const warned = vi.spyOn(console, 'warn').mockImplementation(() => {});
    f.loadKanban.mockRejectedValue(new Error('HTTP 404'));
    await loaderOf(kanban).load();
    expect(f.loadProject).toHaveBeenCalled();
    expect(warned).toHaveBeenCalled();
    f.loadKanban.mockClear();
    f.filterParamsOf.mockReturnValue({ filters: {}, query: '' });
    await loaderOf(Object.assign(kanban, { loaded: false })).load();
    expect(f.loadKanban).not.toHaveBeenCalled();
    warned.mockRestore();
  });

  it('other tabs, the archive included or an incompatible atm keep the parts apart', async () => {
    for (const change of [{ tab: 'list' }, { includeArchived: true }, { viewsFit: 'held' }]) {
      f.loadKanban.mockClear();
      await loaderOf(
        Object.assign(kanban, { tab: 'kanban', includeArchived: false, viewsFit: 'compatible' }, change),
      ).load();
      expect(f.loadKanban).not.toHaveBeenCalled();
    }
  });

  describe('the Graph and Progress tabs (ATM-1352)', () => {
    const HEADING = { ...KANBAN, columns: undefined };
    const GRAPH = { working: [], archived: [] };
    const HISTORY = { working: [{ id: 'T-1' }], archived: [] };

    beforeEach(() => {
      f.loadGraphPage.mockResolvedValue({ ...HEADING, graph: GRAPH });
      f.loadProgressPage.mockResolvedValue({ ...HEADING, history: HISTORY });
    });

    it('the Graph tab is one request, its heading shown and the graph seeded as of that load', async () => {
      kanban.tab = 'graph';
      kanban.showLoaded.mockImplementation(() => (kanban.loadedAt = 42));
      await loaderOf(kanban).load();
      expect(f.loadGraphPage).toHaveBeenCalledWith('p1', new URLSearchParams({ sprint: ':active' }), FETCH, undefined);
      for (const apart of [f.loadKanban, f.loadProject, f.loadTally, f.loadPlan, f.loadStats, f.loadClaims])
        expect(apart).not.toHaveBeenCalled();
      expect(kanban.showLoaded).toHaveBeenCalledWith('p1', { loaded: LOADED, claims: CLAIMS, tally: TALLY });
      expect(kanban.stats).toEqual({ total: 2 });
      expect(f.seedGraph).toHaveBeenCalledWith('p1', 42, GRAPH);
      expect(f.seed).not.toHaveBeenCalled();
    });

    it('the Progress tab is one request, its heading shown and the history seeded for the data’s version', async () => {
      kanban.tab = 'progress';
      kanban.showLoaded.mockImplementation(() => (kanban.dataVersion = 4));
      await loaderOf(kanban).load();
      expect(f.loadProgressPage).toHaveBeenCalledWith(
        'p1',
        new URLSearchParams({ sprint: ':active' }),
        FETCH,
        undefined,
      );
      expect(f.loadProject).not.toHaveBeenCalled();
      expect(f.seedHistory).toHaveBeenCalledWith('p1', 4, HISTORY);
      expect(f.seedGraph).not.toHaveBeenCalled();
    });

    it('a reload unchanged hands nothing new, its graph seeded again', async () => {
      kanban.tab = 'graph';
      const loader = loaderOf(kanban);
      await loader.load();
      await loader.reload();
      expect(kanban.showLoaded).toHaveBeenLastCalledWith('p1', { loaded: null, claims: CLAIMS, tally: TALLY });
      expect(f.seedGraph).toHaveBeenCalledTimes(2);
    });

    it('a route failing asks the parts apart', async () => {
      const warned = vi.spyOn(console, 'warn').mockImplementation(() => {});
      f.loadProgressPage.mockRejectedValue(new Error('HTTP 404'));
      kanban.tab = 'progress';
      await loaderOf(kanban).load();
      expect(f.loadProject).toHaveBeenCalled();
      expect(f.seedHistory).not.toHaveBeenCalled();
      warned.mockRestore();
    });
  });
});
