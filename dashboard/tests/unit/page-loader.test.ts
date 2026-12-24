// ATM-1143: the page's loader on its own. The server's answers (load.ts and its neighbors), the navigation and the
// page it fills are fakes: what is checked is what it asks, with which validators, and what it hands the page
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
  loadTasks: vi.fn(),
  loadArchive: vi.fn(),
  loadClaims: vi.fn(),
  loadWorktrees: vi.fn(),
  loadStats: vi.fn(),
  loadTally: vi.fn(),
  loadProjectSources: vi.fn(),
  returnedMachines: vi.fn(),
}));
vi.mock('../../src/lib/api/http', () => ({ browserFetch: vi.fn(), inApp: false }));
vi.mock('../../src/lib/api/remote', () => ({ listRemoteProjects: vi.fn(), setRemoteHomes: vi.fn() }));
vi.mock('../../src/lib/api/workspace', () => ({
  DEFAULT_WORKSPACE: 'default',
  apiWorkspace: () => f.apiWorkspace,
  setApiWorkspace: (id: string) => (f.apiWorkspace = id),
}));
vi.mock('../../src/lib/navigation', () => ({ currentAddress: () => f.address, navigate: f.navigate }));
vi.mock('../../src/lib/view-store', () => ({ forgetSavedViews: f.forgetSavedViews }));
vi.mock('../../src/lib/kept-projects', () => ({ keepProjects: vi.fn(), keptProjects: () => null }));
vi.mock('../../src/lib/load', () => ({
  loadWorkspaces: f.loadWorkspaces,
  loadProjects: f.loadProjects,
  loadTasks: f.loadTasks,
  loadArchive: f.loadArchive,
}));
vi.mock('../../src/lib/claims', () => ({ loadClaims: f.loadClaims }));
vi.mock('../../src/lib/worktrees', () => ({ loadWorktrees: f.loadWorktrees }));
vi.mock('../../src/lib/stats', () => ({ loadStats: f.loadStats }));
vi.mock('../../src/lib/tally', () => ({ loadTally: f.loadTally }));
vi.mock('../../src/lib/overview-data', () => ({ loadProjectSources: f.loadProjectSources }));
vi.mock('../../src/lib/remote-projects', () => ({
  remoteEntries: vi.fn(),
  remoteSources: vi.fn(),
  sourceKey: vi.fn(),
  returnedMachines: f.returnedMachines,
}));

const { PageLoader } = await import('../../src/lib/page-loader.svelte');

const LOADED = { tasks: [] };
const CLAIMS = new Map();
const TALLY = { working: { tasks: 0 } };

/** The page the loader fills: the fields it reads and writes, and what it hands answers to */
function fakePage() {
  return {
    projectId: 'p1' as string | null,
    collection: 'tasks' as Collection,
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
    archive: [] as unknown[],
    archiveLoaded: false,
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
  f.loadTasks.mockResolvedValue({ unchanged: false, loaded: LOADED, validators: { etag: 'tasks-1' } });
  f.loadClaims.mockResolvedValue(CLAIMS);
  f.loadWorktrees.mockResolvedValue({ unchanged: true });
  f.loadStats.mockResolvedValue({ total: 1 });
  f.loadTally.mockResolvedValue(TALLY);
  f.loadProjectSources.mockResolvedValue([{ project: { id: 'p1' } }]);
  f.loadArchive.mockResolvedValue({ unchanged: false, tasks: [{ id: 'a' }], validators: { etag: 'archive-1' } });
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
    // The tally with the tasks, for the collection shown (ATM-1221)
    expect(page.showLoaded).toHaveBeenCalledWith('p1', {
      loaded: LOADED,
      claims: CLAIMS,
      worktrees: null,
      tally: TALLY,
    });
    expect(f.loadTally).toHaveBeenCalledWith('p1', 'tasks');
    expect(page.showProjectData).toHaveBeenCalledOnce();
    expect(page.updates.checkServerBuild).toHaveBeenCalled();
    expect(loader.loadError).toBeNull();
    await vi.waitFor(() => expect(page.stats).toEqual({ total: 1 }));
  });

  it('the next load asks with the last answers’ validators, and an unchanged answer hands no tasks', async () => {
    const loader = loaderOf(page);
    await loader.load();
    // A load isn't a reload: the document viewer follows reloads only
    expect(loader.reloadedAt).toBe(0);
    f.loadTasks.mockResolvedValue({ unchanged: true });
    f.loadProjects.mockResolvedValue({ unchanged: true });
    const before = Date.now();
    await loader.reload();
    expect(loader.reloadedAt).toBeGreaterThanOrEqual(before);
    expect(f.loadProjects).toHaveBeenLastCalledWith(expect.anything(), { etag: 'list-1' });
    expect(f.loadTasks).toHaveBeenLastCalledWith('p1', expect.anything(), { etag: 'tasks-1' }, 'tasks');
    expect(page.showLoaded).toHaveBeenLastCalledWith('p1', {
      loaded: null,
      claims: CLAIMS,
      worktrees: null,
      tally: TALLY,
    });
    expect(f.forgetSavedViews).toHaveBeenCalledOnce();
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
    expect(loader.projectValidators()).toEqual({ validators: { etag: 'tasks-1' }, worktreesValidators: undefined });
    loader.forgetProject();
    expect(loader.projectValidators()).toEqual({ validators: undefined, worktreesValidators: undefined });
    loader.resumeProject({ validators: { etag: 'kept' }, worktreesValidators: { etag: 'trees' } });
    await loader.reload();
    expect(f.loadTasks).toHaveBeenLastCalledWith('p1', expect.anything(), { etag: 'kept' }, 'tasks');
    expect(f.loadWorktrees).toHaveBeenLastCalledWith('p1', expect.anything(), { etag: 'trees' });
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
    f.loadTasks.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const loading = loader.load();
    await vi.waitFor(() => expect(f.loadTasks).toHaveBeenCalled());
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

  it('the archive is asked once wanted, and again with each load of the project', async () => {
    const loader = loaderOf(page);
    loader.wantArchive();
    loader.wantArchive();
    await vi.waitFor(() => expect(page.archiveLoaded).toBe(true));
    expect(f.loadArchive).toHaveBeenCalledOnce();
    expect(page.archive).toEqual([{ id: 'a' }]);
    await loader.load();
    expect(f.loadArchive).toHaveBeenLastCalledWith('p1', expect.anything(), { etag: 'archive-1' });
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
