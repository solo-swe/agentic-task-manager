import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { LoadedTasks, ProjectEntry, RemoteProject } from '../../src/lib/load';
import type { Task } from '../../src/lib/types';
import { EVERY_KIND } from '../../src/lib/needs-you-choice';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';

// The dashboard's state (lib/state.svelte.ts) alone. What it loads (load.ts, claims.ts, worktrees.ts, stats.ts,
// overview-data.ts), what it offers to update (update-offer.svelte.ts), where it is (navigation.ts), what it keeps (prefs.ts, view-store.ts,
// kept-projects.ts), the app's tabs, the page's build (release-notes.ts), the transport (http.ts), and the rules it
// asks of filters.ts and keys.ts are other modules': faked, recording what they were asked. The address codecs
// (address.ts, routes.ts, tabs.ts, filter-params.ts), the requests' workspace (api/workspace.ts) and the tickets of
// latest.ts are values it works with, kept. The modules together, against a fake atm serve:
// state.integration.test.ts
const f = vi.hoisted(() => ({
  address: '/',
  entry: {} as Record<string, unknown>,
  went: [] as [string, Record<string, unknown> | undefined][],
  did: [] as string[],
  prefs: {} as Record<string, unknown>,
  inApp: false,
  tab: 't1',
  storage: true,
  version: '1.2.0' as string | undefined,
  appTabs: { perWorkspace: false, switchTo: vi.fn<(id: string) => string | null>(() => '/x') },
  loadWorkspaces: vi.fn(),
  loadProjects: vi.fn(),
  listRemote: vi.fn(),
  loadTasks: vi.fn(),
  loadArchive: vi.fn(),
  loadClaims: vi.fn(),
  loadWorktrees: vi.fn(),
  mergeWorktrees: vi.fn(),
  loadStats: vi.fn(),
  loadSync: vi.fn(),
  loadTally: vi.fn(),
  loadProjectSources: vi.fn(),
  keptProjects: vi.fn(),
  keepProjects: vi.fn(),
  /** What the page's update offers were asked, and whether each was told it is in the app */
  updateChecks: [] as string[],
  offers: [] as (() => boolean)[],
  readView: vi.fn(),
  writeView: vi.fn(),
  forgetSavedViews: vi.fn(),
  customization: { value: null as unknown },
  pages: [] as string[],
  /** The tabs remembered as projects' own (project-tabs.ts, ATM-1074): `<project> <tab>` */
  remembered: [] as string[],
  /** Each project's own tab, as project-tabs.ts would put it in the address opening it: none unless a test sets it */
  ownTabs: {} as Record<string, string>,
  /** The tabs shown, as the state told project-tabs.ts last */
  shownTold: [] as string[],
}));
vi.mock('../../src/lib/api/http', () => ({
  get inApp() {
    return f.inApp;
  },
  browserFetch: 'the browser’s fetch',
}));
vi.mock('../../src/lib/navigation', () => ({
  currentAddress: () => f.address,
  currentTab: () => f.tab,
  entryState: () => f.entry,
  navigate: (address: string, options?: Record<string, unknown>) => {
    f.went.push([address, options]);
    f.address = address;
    f.entry = (options?.state as Record<string, unknown>) ?? {};
  },
  back: (steps: number) => (f.did.push(`back ${steps}`), true),
  closeTo: (address: string) => {
    f.did.push(`closeTo ${address}`);
    f.address = address;
  },
  rememberScroll: () => void f.did.push('rememberScroll'),
  showTab: () => void f.did.push('showTab'),
}));
vi.mock('../../src/lib/prefs', () => ({
  getPref: (key: string, fallback: unknown) => (key in f.prefs ? f.prefs[key] : fallback),
  setPref: (key: string, value: unknown) => void (f.prefs[key] = value),
  storageAvailable: () => f.storage,
}));
// Each project's own tab (project-tabs.ts, ATM-1074): what was remembered, and the address it opens on: the test's
// `ownTabs` written in, else the address as given
vi.mock('../../src/lib/project-tabs', () => ({
  rememberTab: (project: string, tab: string) => void f.remembered.push(`${project} ${tab}`),
  onOwnTab: (address: string, project: string, shown: string[]) => {
    f.shownTold = shown;
    const own = f.ownTabs[project];
    return own ? address.replace(/^(\/projects\/[^/?]+)(\/[^/?]+)?/, `$1/${own}`) : address;
  },
}));
vi.mock('../../src/lib/release-notes', () => ({
  dashboardVersion: () => f.version,
}));
vi.mock('../../src/lib/app-tabs.svelte', () => ({ appTabs: f.appTabs }));
// Settings', Help's and the Workspaces screen's one tab (page-tabs.ts, ATM-964): which page was asked for, and which
// of them the page it tells apart is
vi.mock('../../src/lib/page-tabs', () => ({
  openPage: (address: string, names: (a: string) => boolean) =>
    void f.pages.push(
      `${address} ${names('/settings') ? 'settings' : names('/help') ? 'help' : names('/workspaces') ? 'workspaces' : '?'}`,
    ),
}));
// The user's customization (customization.svelte.ts, ATM-903): a value the test sets, every tab shown unless it does
vi.mock('../../src/lib/customization.svelte', async () => {
  f.customization.value = (await import('../../src/lib/customization')).everything();
  return { customization: f.customization };
});
// A machine's projects (api/remote.ts, ATM-1039): what the test answers; the rest of the module its own
vi.mock('../../src/lib/api/remote', async (actual) => ({
  ...(await actual<typeof import('../../src/lib/api/remote')>()),
  listRemoteProjects: f.listRemote,
}));
vi.mock('../../src/lib/load', async (actual) => ({
  DEFAULT_PROJECT_NAME: (await actual<typeof import('../../src/lib/load')>()).DEFAULT_PROJECT_NAME,
  projectsFrom: (await actual<typeof import('../../src/lib/load')>()).projectsFrom,
  loadWorkspaces: f.loadWorkspaces,
  loadProjects: f.loadProjects,
  loadTasks: f.loadTasks,
  loadArchive: f.loadArchive,
}));
vi.mock('../../src/lib/claims', () => ({ loadClaims: f.loadClaims }));
vi.mock('../../src/lib/worktrees', () => ({ loadWorktrees: f.loadWorktrees, mergeWorktrees: f.mergeWorktrees }));
vi.mock('../../src/lib/stats', () => ({ loadStats: f.loadStats }));
vi.mock('../../src/lib/sync-line', () => ({ loadSync: f.loadSync }));
vi.mock('../../src/lib/tally', async (actual) => ({
  ...(await actual<typeof import('../../src/lib/tally')>()),
  loadTally: f.loadTally,
}));
vi.mock('../../src/lib/overview-data', () => ({ loadProjectSources: f.loadProjectSources }));
vi.mock('../../src/lib/kept-projects', () => ({ keptProjects: f.keptProjects, keepProjects: f.keepProjects }));
// What the page offers to update (update-offer.svelte.ts): which checks it was asked for
vi.mock('../../src/lib/update-offer.svelte', () => ({
  UpdateOffer: class {
    constructor(inApp: () => boolean) {
      f.offers.push(inApp);
    }
    async checkServerBuild() {
      f.updateChecks.push('server');
    }
    async checkAppUpdate() {
      f.updateChecks.push('app');
    }
  },
}));
vi.mock('../../src/lib/view-store', async (actual) => ({
  defaultView: (await actual<typeof import('../../src/lib/view-store')>()).defaultView,
  projectKey: (meta: { id?: string } | undefined, tab = '') => `view:${tab}|${meta?.id ?? 'default'}`,
  sanitizeView: (view: unknown) => view,
  readView: f.readView,
  writeView: f.writeView,
  forgetSavedViews: f.forgetSavedViews,
}));
vi.mock('../../src/lib/filters', async (actual) => ({
  ...(await actual()),
  // The rules are filters.ts's: here, the filters keep every task
  filterTasks: (tasks: Task[]) => tasks,
}));
vi.mock('../../src/lib/task-search.svelte', () => ({
  // The search is task-search's: here, it keeps the tasks whose name has the words
  TaskSearch: class {
    matches(tasks: Task[], query: string) {
      return tasks.filter((t) => t.name.includes(query));
    }
  },
}));

const { DashboardState } = await import('../../src/lib/state.svelte');
const { defaultView } = await import('../../src/lib/view-store');
const { everything, readCustomization } = await import('../../src/lib/customization');
const { setApiWorkspace, apiWorkspace } = await import('../../src/lib/api/workspace');
const { remoteHome } = await import('../../src/lib/api/remote');
const { machineLinks } = await import('../../src/lib/machines/links.svelte');

const project = (id: string, missing = false): ProjectEntry => ({
  id,
  name: id,
  path: `/${id}`,
  missing,
  summary: null,
});
const task = (id: string, more: Partial<Task> = {}): Task =>
  ({ id, name: `Task ${id}`, type: 'feature', status: 'todo', ...more }) as Task;

/** A project's tasks as load.ts would give them */
function loaded(name: string, tasks: Task[], more: Partial<LoadedTasks> = {}): LoadedTasks {
  return {
    collection: 'tasks',
    features: ['claims', 'sprints', 'reviews', 'types_and_priorities'],
    archive: 'kept',
    tasks,
    taskMap: new Map(tasks.map((t) => [t.id, t])),
    projectName: name,
    meta: { project: name },
    bytes: 10,
    problems: [],
    archiveHint: null,
    vocab: undefined as never,
    sprints: undefined as never,
    releases: undefined as never,
    ...more,
  };
}
const answered = (l: LoadedTasks, etag = '"t1"') => ({ unchanged: false, loaded: l, validators: { etag } });
const listed = (...projects: ProjectEntry[]) => ({
  unchanged: false,
  projects,
  remote: [] as RemoteProject[],
  remoteListed: [],
  listed: projects,
  validators: { etag: '"l1"' },
});
const settle = async () => {
  for (let i = 0; i < 10; i++) await Promise.resolve();
};

beforeEach(() => {
  f.address = '/';
  f.customization.value = everything();
  f.entry = {};
  f.went = [];
  f.did = [];
  f.prefs = {};
  f.inApp = false;
  f.storage = true;
  f.version = '1.2.0';
  f.appTabs.perWorkspace = false;
  f.appTabs.switchTo.mockReset().mockReturnValue('/x');
  setApiWorkspace('default');
  f.loadWorkspaces.mockReset().mockResolvedValue({ workspaces: [{ id: 'default', projects: 1 }], recent: 'default' });
  f.loadProjects.mockReset().mockResolvedValue(listed(project('p1')));
  f.loadTasks.mockReset().mockResolvedValue(answered(loaded('One', [task('T-1', { key: 'P-1' }), task('T-2')])));
  f.loadArchive.mockReset().mockResolvedValue({ unchanged: false, tasks: [task('T-0')], validators: { etag: '"a"' } });
  f.loadClaims.mockReset().mockResolvedValue(new Map());
  f.loadWorktrees.mockReset().mockResolvedValue({ unchanged: true });
  f.mergeWorktrees.mockReset().mockImplementation((tasks: Task[]) => ({ tasks, branches: new Map() }));
  f.loadStats.mockReset().mockResolvedValue({ progress: 1 });
  f.loadSync.mockReset().mockResolvedValue(null);
  f.loadTally.mockReset().mockResolvedValue(null);
  f.loadProjectSources.mockReset().mockResolvedValue([]);
  f.keptProjects.mockReset().mockReturnValue(null);
  f.keepProjects.mockReset();
  f.updateChecks = [];
  f.offers = [];
  f.readView.mockReset().mockImplementation(() => defaultView());
  f.writeView.mockReset();
  f.forgetSavedViews.mockReset();
  f.remembered = [];
  f.ownTabs = {};
  f.shownTold = [];
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  setApiWorkspace('default');
});

describe('loading', () => {
  it('starts empty and unloaded, read from the address and the preferences', () => {
    f.prefs = { overviewTab: 'agents', boardScope: 'all', boardHidden: ['a', 3], theme: 'nope', autoRefreshSeconds: 9 };
    const s = new DashboardState();
    expect([s.loaded, s.tasks, s.projectName]).toEqual([false, [], 'Task Dashboard']);
    expect([s.overviewTab, s.boardScope, s.boardHidden, s.theme, s.autoRefreshSeconds]).toEqual([
      'agents',
      'all',
      ['a'],
      'default',
      9,
    ]);
    // A tab the preferences don't know: the projects'
    f.prefs = { overviewTab: 'nope' };
    expect(new DashboardState().overviewTab).toBe('projects');
  });

  it('the workspaces, the project list, then the one project’s tasks, claims, worktrees and stats, applied', async () => {
    const s = new DashboardState();
    await s.loader.load();
    expect(f.loadProjects).toHaveBeenCalledWith('the browser’s fetch', undefined);
    expect(f.loadTasks).toHaveBeenCalledWith('p1', 'the browser’s fetch', undefined, 'tasks');
    expect(f.loadClaims).toHaveBeenCalledWith('p1');
    expect(f.loadWorktrees).toHaveBeenCalledWith('p1', 'the browser’s fetch', undefined);
    expect(f.loadStats).toHaveBeenCalledWith('p1');
    expect([s.loaded, s.loader.loadError, s.projectId, s.projectName, s.route]).toEqual([
      true,
      null,
      'p1',
      'One',
      { page: 'project', id: 'p1' },
    ]);
    expect(s.tasks.map((t) => t.id)).toEqual(['T-1', 'T-2']);
    // The landing page showing the one project: its address, in place
    expect(f.went[0]).toEqual(['/projects/p1', { replace: true }]);
    await settle();
    expect(s.stats).toEqual({ progress: 1 });
    expect(s.nameOf('p1')).toBe('One');
  });

  it('the sync status comes with each load, the tasks never waiting for it (ATM-1215)', async () => {
    const synced = { state: 'synced', last_success: '2026-12-23T11:00:00Z', last_failure: null, writes: 'empty' };
    f.loadSync.mockResolvedValue(synced);
    const s = new DashboardState();
    await s.loader.load();
    await settle();
    expect(f.loadSync).toHaveBeenCalledWith('p1');
    expect(s.sync).toEqual(synced);
    const offline = { ...synced, state: 'offline' };
    f.loadSync.mockResolvedValue(offline);
    await s.loader.reload();
    await settle();
    expect(s.sync).toEqual(offline);
  });

  it('the tally comes with the tasks and the filters offer its values; one failing keeps the last (ATM-1221)', async () => {
    const tally = (label: string) => ({
      working: {
        tasks: 1,
        sprints: [],
        values: {
          release: [],
          component: [],
          type: [],
          status: [],
          priority: [],
          label: [{ value: label, tasks: 1 }],
          agent: [],
          stage: [],
        },
      },
      archived: {
        tasks: 0,
        sprints: [],
        values: { release: [], component: [], type: [], status: [], priority: [], label: [], agent: [], stage: [] },
      },
    });
    f.loadTally.mockResolvedValue(tally('ui'));
    const s = new DashboardState();
    await s.loader.load();
    expect(f.loadTally).toHaveBeenCalledWith('p1', 'tasks');
    expect(s.tally).toEqual(tally('ui'));
    expect(s.offered.label).toEqual(['ui']);
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    f.loadTally.mockRejectedValue(new Error('slow'));
    await s.loader.reload();
    expect(s.tally).toEqual(tally('ui'));
    logged.mockRestore();
  });

  it('the old per-project views are forgotten on the first load only (ATM-894)', async () => {
    const s = new DashboardState();
    await s.loader.load();
    await s.loader.load();
    expect(f.forgetSavedViews).toHaveBeenCalledTimes(1);
  });

  it('asked again, with the last answers’ validators; unchanged tasks are kept, claims and worktrees follow', async () => {
    const s = new DashboardState();
    await s.loader.load();
    const tasks = s.tasks;
    const claims = new Map([['T-1', { task: 'T-1' }]]);
    f.loadProjects.mockResolvedValue({ unchanged: true });
    f.loadTasks.mockResolvedValue({ unchanged: true });
    f.loadClaims.mockResolvedValue(claims);
    f.loadWorktrees.mockResolvedValue({ unchanged: false, worktrees: [{ branch: 'b' }], validators: { etag: '"w"' } });
    await s.loader.reload();
    expect(f.loadProjects).toHaveBeenLastCalledWith('the browser’s fetch', { etag: '"l1"' });
    expect(f.loadTasks).toHaveBeenLastCalledWith('p1', 'the browser’s fetch', { etag: '"t1"' }, 'tasks');
    expect(s.tasks).toBe(tasks);
    expect(s.claims).toBe(claims);
    expect(f.mergeWorktrees).toHaveBeenLastCalledWith(tasks, [{ branch: 'b' }]);
    await s.loader.reload();
    expect(f.loadWorktrees).toHaveBeenLastCalledWith('p1', 'the browser’s fetch', { etag: '"w"' });
  });

  it('the worktrees merged in: the tasks and their branches are worktrees.ts’ answer', async () => {
    const merged = [task('T-9')];
    f.mergeWorktrees.mockReturnValue({ tasks: merged, branches: new Map([['T-9', 'dev']]) });
    const s = new DashboardState();
    await s.loader.load();
    expect(s.tasks).toBe(merged);
    expect([...s.taskMap.keys()]).toEqual(['T-9']);
    expect(s.branches.get('T-9')).toBe('dev');
  });

  it('a first load that fails says why; a reload that fails keeps what was shown, logged', async () => {
    f.loadProjects.mockRejectedValueOnce(new Error('HTTP 500'));
    const s = new DashboardState();
    await s.loader.load();
    expect(s.loader.loadError).toBe('HTTP 500');
    await s.loader.load();
    expect([s.loader.loadError, s.loaded]).toEqual([null, true]);
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    f.loadTasks.mockRejectedValue(new Error('offline'));
    await s.loader.reload();
    expect(logged).toHaveBeenCalledWith('Reload failed:', expect.any(Error));
    expect(s.loader.loadError).toBeNull();
    expect(s.tasks.map((t) => t.id)).toEqual(['T-1', 'T-2']);
  });

  it('a reload shows its spinner for 400 ms', async () => {
    vi.useFakeTimers();
    const s = new DashboardState();
    const reloading = s.loader.reload();
    expect(s.loader.reloading).toBe(true);
    await reloading;
    vi.advanceTimersByTime(399);
    expect(s.loader.reloading).toBe(true);
    vi.advanceTimersByTime(1);
    expect(s.loader.reloading).toBe(false);
  });

  it('the worktrees failing leaves the board on the main worktree’s tasks; the stats failing, the last ones', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    f.loadWorktrees.mockRejectedValue(new Error('no'));
    f.loadStats.mockRejectedValue(new Error('slow'));
    f.loadSync.mockRejectedValue(new Error('slow'));
    f.loadTally.mockRejectedValue(new Error('slow'));
    const s = new DashboardState();
    await s.loader.load();
    await settle();
    expect(s.loaded).toBe(true);
    expect([s.stats, s.sync, s.tally]).toEqual([null, null, null]);
    expect(logged.mock.calls.map(([m]) => m)).toEqual([
      'Loading the worktrees failed:',
      'Loading the tally failed:',
      'Loading the stats failed:',
      'Loading the sync status failed:',
    ]);
  });

  it('several projects: the overview, every project’s sources loaded, no project opened', async () => {
    const sources = [{ project: project('a') }];
    f.loadProjects.mockResolvedValue(listed(project('a'), project('b')));
    f.loadProjectSources.mockResolvedValue(sources);
    const s = new DashboardState();
    await s.loader.load();
    expect(s.route).toEqual({ page: 'overview' });
    expect([s.projectId, s.loaded, s.projectSourcesLoaded]).toEqual([null, false, true]);
    expect(f.loadTasks).not.toHaveBeenCalled();
    expect(f.loadProjectSources).toHaveBeenCalledWith([project('a'), project('b')], []);
    expect(s.projectSources).toBe(sources);
  });

  it('another workspace in the address: requests go to its routes, what the last one listed forgotten', async () => {
    f.address = '/w/work/projects/w1';
    f.loadProjects.mockResolvedValue(listed(project('w1')));
    const s = new DashboardState();
    await s.loader.load();
    expect([apiWorkspace(), s.workspace, s.projectId]).toEqual(['work', 'work', 'w1']);
    expect(f.loadProjects).toHaveBeenCalledWith('the browser’s fetch', undefined);
  });

  it('`/` opens the workspace opened last (ADR-003 §5); a page named stays', async () => {
    f.loadWorkspaces.mockResolvedValue({ workspaces: [{ id: 'default' }, { id: 'work' }], recent: 'work' });
    const s = new DashboardState();
    await s.loader.load();
    expect(f.went[0]).toEqual(['/w/work', { replace: true }]);
    expect(s.workspaces.map((w) => w.id)).toEqual(['default', 'work']);
    f.address = '/projects/p1';
    f.went = [];
    await new DashboardState().loader.load();
    expect(f.went).toEqual([]);
  });

  it('in the app: the list kept for the next start; the first load shows the list kept last, before the fresh one', async () => {
    f.inApp = true;
    let answer: (v: unknown) => void = () => {};
    f.loadProjects.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    f.keptProjects.mockReturnValue({ projects: [project('p1')], remote: [], validators: { etag: '"k"' } });
    const s = new DashboardState();
    const loading = s.loader.load();
    await settle();
    // Shown from the list kept, before atm answered
    expect(f.loadTasks).toHaveBeenCalledWith('p1', 'the browser’s fetch', undefined, 'tasks');
    expect(s.loaded).toBe(true);
    answer(listed(project('p1')));
    await loading;
    expect(f.loadProjects).toHaveBeenCalledWith('the browser’s fetch', { etag: '"k"' });
    expect(f.keepProjects).toHaveBeenCalledWith('default', [project('p1')], [], { etag: '"l1"' });
    // The same page: not loaded again
    expect(f.loadTasks).toHaveBeenCalledTimes(1);
  });

  // ATM-1039 (docs/remote-projects-design.md §5.1): another machine's projects, read through it
  describe('in the app, the workspace’s remote projects', () => {
    const remote = (over: Partial<RemoteProject> = {}): RemoteProject => ({
      machine: 'box',
      machineName: 'Build box',
      workspace: 'work',
      all: false,
      id: 'atm',
      name: 'ATM',
      ...over,
    });
    const withRemote = (...entries: RemoteProject[]) => ({ ...listed(project('p1')), remote: entries });
    const there = (...ids: string[]) => ({
      ok: true as const,
      unchanged: false as const,
      projects: ids.map((id) => ({ id, name: id.toUpperCase(), path: `/home/me/${id}` })),
      tag: '"r1"',
    });

    beforeEach(() => {
      f.inApp = true;
      f.listRemote.mockReset();
    });

    it('come after its own, under their page IDs, marked with their machine, and requests find their home', async () => {
      f.loadProjects.mockResolvedValue(withRemote(remote()));
      f.listRemote.mockResolvedValue(there('atm', 'other'));
      const s = new DashboardState();
      await s.loader.load();
      expect(s.projects.map((p) => [p.id, p.name])).toEqual([
        ['p1', 'p1'],
        ['atm@box', 'ATM @ Build box'],
      ]);
      expect(f.listRemote).toHaveBeenCalledWith('box', 'work', undefined);
      // ATM-1045 (I40): what is kept for the next start is atm's answer here (the workspace's entries), never the
      // machine's: its projects' names and paths stay in memory
      expect(f.keepProjects).toHaveBeenCalledOnce();
      expect(f.keepProjects).toHaveBeenCalledWith('default', [project('p1')], [], { etag: '"l1"' });
      expect(JSON.stringify(f.keepProjects.mock.calls)).not.toContain('/home/me/');
      expect(remoteHome('atm@box')).toEqual({
        machine: 'box',
        machineName: 'Build box',
        workspace: 'work',
        project: 'atm',
      });
    });

    it('asked again with the tag got; unchanged, or not read, the last answer stays; none listed, none known', async () => {
      f.loadProjects.mockResolvedValue(withRemote(remote()));
      f.listRemote.mockResolvedValueOnce(there('atm'));
      const s = new DashboardState();
      await s.loader.load();
      const shown = s.projects;
      f.listRemote.mockResolvedValueOnce({ ok: true, unchanged: true });
      await s.loader.reload();
      expect(f.listRemote).toHaveBeenLastCalledWith('box', 'work', '"r1"');
      expect(s.projects).toEqual(shown);
      f.listRemote.mockResolvedValueOnce({ ok: false, message: 'offline' });
      await s.loader.reload();
      expect(s.projects.map((p) => [p.id, p.path])).toEqual([
        ['p1', '/p1'],
        ['atm@box', '/home/me/atm'],
      ]);
      f.loadProjects.mockResolvedValue(listed(project('p1')));
      await s.loader.reload();
      expect([s.projects.map((p) => p.id), remoteHome('atm@box')]).toEqual([['p1'], undefined]);
    });

    it('started from the list kept, an unchanged answer still lists them, and their page opens', async () => {
      f.address = '/projects/atm@box';
      f.keptProjects.mockReturnValue({ projects: [project('p1')], remote: [remote()], validators: { etag: '"k"' } });
      f.loadProjects.mockResolvedValue({ unchanged: true });
      f.listRemote.mockResolvedValue(there('atm'));
      const s = new DashboardState();
      await s.loader.load();
      await settle();
      expect(s.projects.map((p) => p.id)).toEqual(['p1', 'atm@box']);
      expect(f.loadTasks).toHaveBeenCalledWith('atm@box', 'the browser’s fetch', undefined, 'tasks');
    });

    it('a machine that doesn’t answer in time shows what the workspace names', async () => {
      vi.useFakeTimers();
      f.loadProjects.mockResolvedValue(withRemote(remote()));
      f.listRemote.mockReturnValue(new Promise(() => {}));
      const s = new DashboardState();
      const loading = s.loader.load();
      await vi.advanceTimersByTimeAsync(3000);
      await loading;
      vi.useRealTimers();
      expect(s.projects.map((p) => [p.id, p.name, p.path])).toEqual([
        ['p1', 'p1', '/p1'],
        ['atm@box', 'ATM @ Build box', ''],
      ]);
    });

    it('a remote project’s page: its own name marked; down while its machine isn’t connected', async () => {
      f.address = '/projects/atm@box';
      f.loadProjects.mockResolvedValue(withRemote(remote()));
      f.listRemote.mockResolvedValue(there('atm'));
      const s = new DashboardState();
      await s.loader.load();
      expect(f.loadTasks).toHaveBeenCalledWith('atm@box', 'the browser’s fetch', undefined, 'tasks');
      expect(s.projectName).toBe('One @ Build box');
      expect(s.remoteDown).toBe(false);
      machineLinks.states = { box: { state: { kind: 'offline' }, words: 'Build box offline', toldAt: 0 } };
      expect(s.remoteDown).toBe(true);
      machineLinks.states = { box: { state: { kind: 'connected' }, words: null, toldAt: 0 } };
      expect(s.remoteDown).toBe(false);
      machineLinks.states = {};
      // Paged once its atm is known to speak this page's API (ATM-1241); before, or an older one, the loaded tasks
      machineLinks.fits = {};
      expect(s.pagedViews).toBe(false);
      machineLinks.fits = { box: 'server-older' };
      expect(s.pagedViews).toBe(false);
      machineLinks.fits = { box: 'compatible' };
      expect(s.pagedViews).toBe(true);
      machineLinks.fits = {};
    });

    // ATM-1041 (§5.4): a machine that isn't connected leaves its projects out of the views across projects
    it('the views across projects: a machine not connected left out, said, and not asked for their sources', async () => {
      f.loadProjects.mockResolvedValue(withRemote(remote(), remote({ id: 'other', name: 'Other' })));
      f.listRemote.mockResolvedValue(there('atm', 'other'));
      machineLinks.states = { box: { state: { kind: 'offline' }, words: 'Build box offline', toldAt: 0 } };
      const s = new DashboardState();
      await s.loader.load();
      expect(s.absent).toEqual([{ machine: 'box', machineName: 'Build box', projects: 2, why: 'offline' }]);
      expect(s.present.map((p) => p.id)).toEqual(['p1']);
      expect(f.loadProjectSources).toHaveBeenLastCalledWith([project('p1')], []);
      const before = s.absent;
      machineLinks.states = { box: { state: { kind: 'connected' }, words: null, toldAt: 0 } };
      expect([s.absent, s.present.map((p) => p.id)]).toEqual([[], ['p1', 'atm@box', 'other@box']]);
      // Connected again: the machine's workspace read again, and their tasks asked for; nothing changed, nothing asked
      f.loadProjectSources.mockClear();
      f.listRemote.mockClear();
      await s.loader.machinesChanged(before);
      expect(f.listRemote).toHaveBeenCalledTimes(1);
      expect(f.loadProjectSources).toHaveBeenCalledTimes(1);
      expect(f.loadProjectSources.mock.calls[0][0].map((p: { id: string }) => p.id)).toEqual([
        'p1',
        'atm@box',
        'other@box',
      ]);
      await s.loader.machinesChanged([]);
      expect(f.loadProjectSources).toHaveBeenCalledTimes(1);

      // While a load is out: done once it is over, not beside it
      let answer: (v: unknown) => void = () => {};
      f.loadProjects.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
      const out = s.loader.reload();
      await settle();
      const asked = f.loadProjects.mock.calls.length;
      await s.loader.machinesChanged(before);
      expect(f.loadProjects.mock.calls.length).toBe(asked);
      answer({ unchanged: true });
      await out;
      await settle();
      expect(f.loadProjects.mock.calls.length).toBe(asked + 1);
      machineLinks.states = {};
    });

    it('a machine connected again off the overview: nothing asked until the overview loads', async () => {
      f.address = '/projects/p1';
      f.loadProjects.mockResolvedValue(withRemote(remote()));
      f.listRemote.mockResolvedValue(there('atm'));
      const s = new DashboardState();
      await s.loader.load();
      f.loadProjectSources.mockClear();
      await s.loader.machinesChanged([{ machine: 'box', machineName: 'Build box', projects: 1, why: 'offline' }]);
      expect(f.loadProjectSources).not.toHaveBeenCalled();
    });
  });

  it('a project the address names that isn’t listed is its own page; none listed says how to add one', async () => {
    f.address = '/projects/zz';
    const s = new DashboardState();
    await s.loader.load();
    expect(s.route).toEqual({ page: 'unknown', id: 'zz' });
    f.address = '/';
    f.loadProjects.mockResolvedValue(listed());
    const none = new DashboardState();
    await none.loader.load();
    expect(none.route).toEqual({ page: 'none' });
  });
});

describe('answers that come late (ATM-675, ATM-781)', () => {
  it('a poll while a load is out waits, and is done once that load is over, however many ticks came', async () => {
    const s = new DashboardState();
    await s.loader.load();
    let answer: (v: unknown) => void = () => {};
    f.loadProjects.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    const out = s.loader.reload();
    await settle();
    const before = f.loadProjects.mock.calls.length;
    s.loader.poll();
    s.loader.poll();
    expect(f.loadProjects.mock.calls.length).toBe(before);
    answer({ unchanged: true });
    await out;
    await settle();
    expect(f.loadProjects.mock.calls.length).toBe(before + 1);
  });

  it('the stats of a project no longer shown are dropped', async () => {
    let answer: (v: unknown) => void = () => {};
    f.loadStats.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2')));
    f.address = '/projects/p1';
    const s = new DashboardState();
    await s.loader.load();
    f.address = '/projects/p2';
    await s.loader.reload();
    answer({ stale: true });
    await settle();
    expect(s.stats).toEqual({ progress: 1 });
  });

  it('a project’s answer coming after another is shown changes nothing', async () => {
    f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2')));
    f.address = '/projects/p1';
    let answer: (v: unknown) => void = () => {};
    f.loadTasks.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    const s = new DashboardState();
    const first = s.loader.load();
    await settle();
    f.address = '/projects/p2';
    f.loadTasks.mockResolvedValueOnce(answered(loaded('Two', [task('B-1')])));
    await s.loader.reload();
    answer(answered(loaded('One', [task('A-1')])));
    await first;
    expect([s.projectId, s.projectName, s.tasks.map((t) => t.id)]).toEqual(['p2', 'Two', ['B-1']]);
  });
});

describe('a project shown again (T-525)', () => {
  it('is shown at once from what was kept of it, before its files are asked again', async () => {
    f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2')));
    f.address = '/projects/p1';
    const s = new DashboardState();
    await s.loader.load();
    f.address = '/projects/p2';
    f.loadTasks.mockResolvedValueOnce(answered(loaded('Two', [task('B-1')])));
    s.onNavigate();
    await settle();
    expect(s.projectName).toBe('Two');
    // Back to p1: shown from what was kept, while its load is still out
    let answer: (v: unknown) => void = () => {};
    f.loadTasks.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)));
    f.address = '/projects/p1';
    s.onNavigate();
    expect([s.projectId, s.projectName, s.loaded]).toEqual(['p1', 'One', true]);
    answer({ unchanged: true });
    await settle();
    expect(f.loadTasks).toHaveBeenLastCalledWith('p1', 'the browser’s fetch', { etag: '"t1"' }, 'tasks');
  });

  it('a card tab’s vocabulary (ATM-1110): the project shown’s, or one kept; none for a project not loaded', async () => {
    f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2'), project('p3')));
    const vocab = DEFAULT_VOCABULARY;
    f.loadTasks.mockResolvedValue(answered(loaded('One', [task('T-1')], { vocab })));
    f.address = '/projects/p1';
    const s = new DashboardState();
    expect(s.cardVocab('p1')).toBeNull();
    await s.loader.load();
    expect(s.cardVocab('p1')).toEqual(vocab);
    expect(s.cardVocab('p2')).toBeNull();
    f.address = '/projects/p2';
    const shipping = {
      ...vocab,
      statuses: vocab.statuses.map((d) => (d.id === 'done' ? { ...d, label: 'Shipped' } : d)),
    };
    f.loadTasks.mockResolvedValueOnce(answered(loaded('Two', [task('B-1')], { vocab: shipping })));
    s.onNavigate();
    await settle();
    expect(s.cardVocab('p2')).toEqual(shipping);
    // p1's as kept, its own (not p2's, shown); p3 never loaded
    expect(s.cardVocab('p1')).toEqual(vocab);
    expect(s.cardVocab('p3')).toBeNull();
  });
});

describe('a reference a task makes', () => {
  it('this project’s task by its key, as the task’s view links it (ATM-1239); another’s as its view found it', () => {
    const s = new DashboardState();
    const other = `3f2a9c1e:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b`;
    const one = task('T-1', {
      derived: {
        linked: [{ id: 'T-2', key: 'P-2', name: 'Two', archived: false }],
        foreign: { [other]: { project: '3f2a9c1e', found: true, key: 'LIB-4', name: 'Lib four', places: [] } },
      },
    } as unknown as Partial<Task>);
    expect(s.refOf('T-2', one)).toEqual({
      label: 'P-2',
      task: { id: 'T-2', key: 'P-2', name: 'Two', archived: false },
    });
    expect(s.refOf(other, one).label).toBe('LIB-4');
    // Not linked by it (or no task given): in short, as the page knows nothing more of it
    expect(s.refOf('T-9', one)).toEqual({ label: 'T-9' });
    expect(s.refOf('T-2')).toEqual({ label: 'T-2' });
  });
});

describe('the address', () => {
  async function onProject() {
    f.address = '/projects/p1/kanban';
    const s = new DashboardState();
    await s.loader.load();
    f.went = [];
    return s;
  }

  it('an older address’s dialog flag (?about, ?help) opens nothing and goes nowhere: About and Help are pages (ATM-964)', () => {
    const s = new DashboardState();
    f.address = '/projects/p1/kanban?about&help';
    s.onNavigate();
    expect([s.dialog, s.address]).toEqual([null, '/projects/p1/kanban?about&help']);
    expect(f.went).toEqual([]);
  });

  it('a document named opens in the viewer; the same one stays the same reference', () => {
    const s = new DashboardState();
    f.address = '/?doc=docs%2Fa.md';
    s.onNavigate();
    const ref = s.docRef;
    expect(ref).toEqual({ path: 'docs/a.md' });
    s.onNavigate();
    expect(s.docRef).toBe(ref);
  });

  it('an overview tab named is the one remembered; another page reloads', async () => {
    f.loadProjects.mockResolvedValue(listed(project('a'), project('b')));
    const s = new DashboardState();
    await s.loader.load();
    const asked = f.loadProjects.mock.calls.length;
    f.address = '/agents';
    s.onNavigate();
    expect([s.overviewTab, f.prefs.overviewTab]).toEqual(['agents', 'agents']);
    f.address = '/projects/a';
    s.onNavigate();
    await settle();
    expect(f.loadProjects.mock.calls.length).toBe(asked + 1);
  });

  it('on the project’s page: its tab follows; a task named opens its details, by its key once atm answers; none closes them', async () => {
    const s = await onProject();
    f.address = '/projects/p1/list?task=T-1';
    s.onNavigate();
    // Asked of atm as the address names it (ATM-1239)
    expect([s.tab, s.detailOpen, s.detailId]).toEqual(['list', true, 'T-1']);
    expect(f.went).toEqual([]);
    // atm answered: named otherwise than by its key, the key, in place; by its key already, nothing
    s.nameShownTask(task('T-1', { key: 'P-1' }));
    expect(f.went).toEqual([['/projects/p1/list?task=P-1', { replace: true, state: {} }]]);
    f.address = '/projects/p1/list?task=P-1';
    s.nameShownTask(task('T-1', { key: 'P-1' }));
    expect(f.went).toHaveLength(1);
    f.address = '/projects/p1/list';
    s.onNavigate();
    expect(s.detailOpen).toBe(false);
    // Closed, or with no task in the address, nothing is renamed
    s.nameShownTask(task('T-1', { key: 'P-1' }));
    expect(f.went).toHaveLength(1);
  });

  it('a task opened by its address on the first load opens its details', async () => {
    f.address = '/projects/p1/kanban?task=P-1';
    const s = new DashboardState();
    await s.loader.load();
    expect([s.detailOpen, s.detailId]).toEqual([true, 'P-1']);
  });
});

describe('a task’s details', () => {
  async function onProject() {
    f.address = '/projects/p1/kanban';
    const s = new DashboardState();
    await s.loader.load();
    f.went = [];
    return s;
  }

  it('open in the address as named, a new entry; another task’s replace them, one atm may not have too', async () => {
    const s = await onProject();
    s.showDetail('P-1');
    s.showDetail('T-2');
    s.showDetail('nope');
    // Whether a reference names a task is atm's to say when it is read (the details then say it names none)
    expect(f.went).toEqual([
      ['/projects/p1/kanban?task=P-1', { replace: false }],
      ['/projects/p1/kanban?task=T-2', { replace: true }],
      ['/projects/p1/kanban?task=nope', { replace: true }],
    ]);
    expect(s.detailId).toBe('nope');
    expect(s.taskAddress(task('T-2'))).toBe('/projects/p1/kanban?task=T-2');
  });

  it('tab-focused in the app, a task opens its own page in the tab (ATM-809)', async () => {
    f.inApp = true;
    f.prefs = { layout: 'tab' };
    const s = await onProject();
    s.showDetail('P-1');
    expect(f.went).toEqual([['/projects/p1/tasks/P-1', undefined]]);
    expect(s.taskAddress(task('T-1', { key: 'P-1' }))).toBe('/projects/p1/tasks/P-1');
  });

  it('closing them goes to the page without the task', async () => {
    const s = await onProject();
    s.showDetail('T-1');
    s.closeDetail();
    expect([s.detailOpen, f.did]).toEqual([false, ['closeTo /projects/p1/kanban']]);
    // Nothing named: nothing to close in the address
    s.closeDetail();
    expect(f.did).toHaveLength(1);
  });

  it('a task opened on the Omniboard opens over it, its project loaded underneath, the address as it was', async () => {
    f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2')));
    const s = new DashboardState();
    await s.loader.load();
    await s.openOnBoard('p1', 'T-2');
    expect([s.peeking, s.detailOpen, s.detailId, f.went]).toEqual([true, true, 'T-2', []]);
    // Peeking, the address isn't renamed to its key either
    s.nameShownTask(task('T-2', { key: 'P-2' }));
    expect(f.went).toEqual([]);
    // atm says the project hasn't it: its project's page instead, with it named
    await s.openOnBoard('p1', 'nope');
    s.shownTaskMissing();
    expect([s.peeking, s.detailOpen]).toEqual([false, false]);
    expect(f.went.at(-1)?.[0]).toBe('/projects/p1?task=nope');
  });

  it('a reference atm says names no task, on the project’s page: the details stay, saying so', async () => {
    const s = await onProject();
    s.showDetail('nope');
    const went = f.went.length;
    s.shownTaskMissing();
    expect([s.detailOpen, f.went.length]).toEqual([true, went]);
  });
});

describe('the document viewer', () => {
  it('opens a document as the viewer’s own entry, one deeper each time', () => {
    const s = new DashboardState();
    s.openDocument({ path: 'a.md' });
    s.openDocument({ path: 'b.md' });
    expect(f.went.map(([a, o]) => [a, o?.state])).toEqual([
      ['/?doc=a.md', { atmDocument: true, atmDocumentDepth: 1 }],
      ['/?doc=b.md', { atmDocument: true, atmDocumentDepth: 2 }],
    ]);
    expect(s.docRef).toEqual({ path: 'b.md' });
  });

  it('Back and Close go back past the viewer’s own entries; one opened from a link closes in place', () => {
    const s = new DashboardState();
    f.entry = { atmDocument: true, atmDocumentDepth: 3 };
    s.documentBack();
    s.closeDocument();
    expect(f.did).toEqual(['back 1', 'back 3']);
    f.entry = { atmDocument: true };
    s.closeDocument();
    expect(f.did.at(-1)).toBe('back 1');
    f.entry = {};
    f.address = '/?doc=a.md';
    s.documentBack();
    expect([s.docRef, f.went.at(-1)]).toEqual([null, ['/', { replace: true }]]);
  });

  it('where a document opens: the viewer over the page; tab-focused on a project, its own page', async () => {
    const s = new DashboardState();
    expect(s.documentAddress({ path: 'a.md' })).toBe('/?doc=a.md');
    f.inApp = true;
    f.prefs = { layout: 'tab' };
    f.address = '/projects/p1';
    const tabbed = new DashboardState();
    await tabbed.loader.load();
    expect(tabbed.documentAddress({ path: 'docs/a.md' })).toBe('/projects/p1/documents/docs/a.md');
    tabbed.openDocument({ path: 'docs/a.md' });
    expect(f.went.at(-1)).toEqual(['/projects/p1/documents/docs/a.md', undefined]);
  });
});

describe('the project’s view', () => {
  it('restored on the first load from the tab’s, its filters and search applied; saved under its key', async () => {
    f.readView.mockImplementation(() => ({
      ...defaultView(),
      query: 'Task',
      listSort: 'priority',
      graphDimDone: true,
    }));
    f.address = '/projects/p1/kanban';
    const s = new DashboardState();
    await s.loader.load();
    expect(f.readView).toHaveBeenCalledWith('view:t1|p1');
    expect([s.view.query, s.view.listSort, s.view.graphDimDone, s.view.key]).toEqual([
      'Task',
      'priority',
      true,
      'view:t1|p1',
    ]);
    s.view.listGroupBy = 'label';
    s.view.save();
    expect(f.writeView).toHaveBeenCalledWith(
      'view:t1|p1',
      expect.objectContaining({ listGroupBy: 'label', query: 'Task' }),
    );
    // Searched by the words kept: the search is filters.ts' (faked)
    expect(s.searched.map((t) => t.id)).toEqual(['T-1', 'T-2']);
  });

  it('no key yet: nothing saved', () => {
    new DashboardState().view.save();
    expect(f.writeView).not.toHaveBeenCalled();
  });

  it('another of the app’s tabs of the project: its own view', async () => {
    f.address = '/projects/p1/kanban';
    const s = new DashboardState();
    await s.loader.load();
    s.syncFilterParams();
    f.tab = 't2';
    f.readView.mockImplementation(() => ({ ...defaultView(), query: 'theirs' }));
    s.onNavigate();
    expect([s.view.key, s.view.query]).toEqual(['view:t2|p1', 'theirs']);
    f.tab = 't1';
  });

  it('opened from “needs you”: the Kanban board, filtered to what waits for a review or a decision', async () => {
    f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2')));
    const s = new DashboardState();
    await s.loader.load();
    s.openProject('p1', { needsYou: true });
    expect(f.address).toBe('/projects/p1/kanban');
    await s.loader.reload();
    expect([...s.view.filters.status].sort()).toEqual(['blocked', 'in_review']);
  });
});

describe('the filters and the search', () => {
  it('a filter toggled, all cleared, the sprints chosen, the rest cleared', () => {
    const s = new DashboardState();
    s.view.toggleFilter('type', 'bug');
    expect([...s.view.filters.type]).toEqual(['bug']);
    s.view.query = 'x';
    s.view.setSprintScope(['S1']);
    s.view.clearNarrowing();
    expect([[...s.view.filters.type], [...s.view.filters.sprint], s.view.query]).toEqual([[], ['S1'], '']);
    s.view.toggleFilter('type', 'bug');
    s.view.clearFilters();
    expect([[...s.view.filters.type], [...s.view.filters.sprint], s.view.query]).toEqual([[], [], '']);
  });

  it('written into the address on a project’s view: a filter a step, the search in place', async () => {
    // A project without sprints, its view on every task
    f.readView.mockImplementation(() => ({ ...defaultView(), filters: { ...defaultView().filters, sprint: [] } }));
    f.address = '/projects/p1/kanban';
    const s = new DashboardState();
    await s.loader.load();
    f.went = [];
    // Nothing to write until the view has been restored and written once
    s.syncFilterParams();
    s.view.toggleFilter('type', 'feature');
    s.syncFilterParams();
    expect(f.went.at(-1)).toEqual(['/projects/p1/kanban?type=feature', { replace: false }]);
    s.view.query = 'Task';
    s.syncFilterParams();
    expect(f.went.at(-1)).toEqual(['/projects/p1/kanban?type=feature&q=Task', { replace: true }]);
  });

  it('a status’s list: the address of those tasks, every sprint, a step', async () => {
    f.address = '/projects/p1/overview';
    const s = new DashboardState();
    s.showStatus('done');
    expect(f.went.at(-1)?.[0]).toBe('/projects/p1/list?status=done');
    expect(s.statusesAddress('/projects/p1/list', ['todo'])).toBe('/projects/p1/list?status=todo');
  });
});

describe('the tabs the user’s views show (ATM-903)', () => {
  const listAndGraph = () =>
    readCustomization({
      project_view: [
        { tab: 'list', shown: true },
        { tab: 'graph', shown: true },
      ],
      all_projects_view: [
        { tab: 'board', shown: true },
        { tab: 'list', shown: true },
      ],
    });

  it('a project’s address without a tab opens on its view’s first; one naming a tab shows it, even hidden', () => {
    f.customization.value = listAndGraph();
    f.address = '/projects/p1';
    expect(new DashboardState().tab).toBe('list');
    f.address = '/projects/p1/inbox';
    expect(new DashboardState().tab).toBe('inbox');
  });

  it('All projects’ remembered tab when its view still shows it, else its first', () => {
    f.customization.value = listAndGraph();
    f.prefs = { overviewTab: 'list' };
    expect(new DashboardState().overviewTab).toBe('list');
    f.prefs = { overviewTab: 'agents' };
    expect(new DashboardState().overviewTab).toBe('board');
  });

  it('a project shown without a tab in its address opens on its view’s first, never the tab shown before (ATM-1122)', async () => {
    f.customization.value = listAndGraph();
    f.address = '/projects/p1';
    for (const before of ['graph', 'agents', 'list'] as const) {
      const s = new DashboardState();
      s.tab = before;
      await s.loader.load();
      expect(s.tab).toBe('list');
    }
  });

  describe('switching projects: each its own tab, whatever the order (ATM-1122)', () => {
    /** Projects p1, p2 and p3 visited in `order`, each at `address(id)`: the tab each one showed */
    async function visit(order: string[], address: (id: string) => string) {
      f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2'), project('p3')));
      f.loadTasks.mockImplementation(async (id: string) => answered(loaded(id, [task(`${id}-1`)])));
      f.address = address(order[0]);
      const s = new DashboardState();
      await s.loader.load();
      const shown: Record<string, string> = { [order[0]]: s.tab };
      for (const id of order.slice(1)) {
        f.address = address(id);
        s.onNavigate();
        await settle();
        shown[id] = s.tab;
      }
      return shown;
    }
    const own: Record<string, string> = { p1: 'list', p2: 'inbox', p3: 'timeline' };

    it('each left on a tab of its own shows it, top to bottom and bottom to top', async () => {
      const at = (id: string) => `/projects/${id}/${own[id]}`;
      expect(await visit(['p1', 'p2', 'p3', 'p1', 'p2', 'p3'], at)).toEqual(own);
      expect(await visit(['p3', 'p2', 'p1', 'p3', 'p2', 'p1'], at)).toEqual(own);
    });

    it('one not opened yet, its address naming no tab, shows the first, whichever project and tab came before', async () => {
      const first = { p1: 'kanban', p2: 'kanban', p3: 'kanban' };
      // Reached from a project on another tab: a project's own tab, then the next with none named
      const fromOthers = async (order: string[]) =>
        visit(order, (id) => (id === order[0] ? `/projects/${id}/inbox` : `/projects/${id}`));
      expect(await fromOthers(['p1', 'p2', 'p3'])).toEqual({ ...first, p1: 'inbox' });
      expect(await fromOthers(['p3', 'p2', 'p1'])).toEqual({ ...first, p3: 'inbox' });
    });

    it('shown again from what was kept of it, it shows its own tab or its first, not the last one’s', async () => {
      // p1 on the timeline, p2 on the inbox, then p1 again with no tab named: kept (T-525), and still its first
      const order = ['p1', 'p2', 'p1'];
      const tabs = ['/projects/p1/timeline', '/projects/p2/inbox', '/projects/p1'];
      let step = 0;
      const shown = await visit(order, () => tabs[step++]);
      expect(shown).toEqual({ p1: 'kanban', p2: 'inbox' });
    });
  });

  describe('each project remembers its own tab (ATM-1074)', () => {
    beforeEach(() => {
      f.loadProjects.mockResolvedValue(listed(project('p1'), project('p2'), project('p3')));
      f.loadTasks.mockImplementation(async (id: string) => answered(loaded(id, [task(`${id}-1`)])));
    });

    it('a tab its address names becomes the project’s own: on load, on a link, on a tab chosen', async () => {
      f.address = '/projects/p1/inbox';
      const s = new DashboardState();
      await s.loader.load();
      f.address = '/projects/p2/timeline';
      s.onNavigate();
      await settle();
      s.selectTab('graph');
      // In the order shown (a project switch shows it twice: kept, then loaded; the same tab again writes nothing)
      expect([...new Set(f.remembered)]).toEqual(['p1 inbox', 'p2 timeline', 'p2 graph']);
    });

    it('an address naming no tab remembers nothing: the first tab shown is not chosen', async () => {
      f.address = '/projects/p1';
      const s = new DashboardState();
      await s.loader.load();
      expect(s.tab).toBe('kanban');
      expect(f.remembered).toEqual([]);
    });

    it('All projects’ tabs are not a project’s', async () => {
      f.address = '/board';
      const s = new DashboardState();
      await s.loader.load();
      s.selectTab('list');
      expect(f.remembered).toEqual([]);
    });

    it('another project opens on its own tab, not the one carried over, with the tabs the user’s view shows', async () => {
      f.customization.value = readCustomization({
        project_view: [
          { tab: 'list', shown: true },
          { tab: 'graph', shown: false },
          { tab: 'inbox', shown: true },
        ],
      });
      f.address = '/projects/p1/list';
      const s = new DashboardState();
      await s.loader.load();
      f.ownTabs = { p2: 'inbox' };
      s.openProject('p2');
      expect(f.address).toBe('/projects/p2/inbox');
      expect(f.shownTold).toEqual(expect.arrayContaining(['list', 'inbox']));
      expect(f.shownTold).not.toContain('graph');
    });

    it('a tab asked for wins over the project’s own', async () => {
      f.address = '/projects/p1/list';
      const s = new DashboardState();
      await s.loader.load();
      f.ownTabs = { p2: 'inbox' };
      s.openProject('p2', { view: 'graph' });
      expect(f.address).toBe('/projects/p2/graph');
    });

    it('All projects is not opened on a project’s tab', async () => {
      f.address = '/projects/p1/list';
      const s = new DashboardState();
      await s.loader.load();
      f.ownTabs = { p1: 'inbox' };
      expect(s.projectAddress(null)).not.toContain('inbox');
    });
  });
});

describe('pages, tabs and workspaces', () => {
  it('a view selected is a step in the address, only when another', () => {
    const s = new DashboardState();
    f.address = '/projects/p1/kanban';
    s.tab = 'kanban';
    s.selectTab('kanban');
    s.selectTab('list');
    expect(f.went).toEqual([['/projects/p1/list', undefined]]);
    expect(s.tab).toBe('list');
  });

  it('an overview tab selected: remembered, and a step to it when another', () => {
    const s = new DashboardState();
    s.overviewTab = 'projects';
    s.selectOverviewTab('projects');
    expect([f.went, f.prefs.overviewTab]).toEqual([[], 'projects']);
    s.selectOverviewTab('agents');
    expect(f.went).toEqual([['/agents', undefined]]);
  });

  it('a project opened: a step to its page, on a view or with a task', () => {
    const s = new DashboardState();
    f.address = '/projects';
    s.openProject('p1', { view: 'graph' });
    s.openProject('p1', { task: 'T-1' });
    s.openProject(null);
    // From the project's page, its view stays
    expect(f.went.map(([a]) => a)).toEqual(['/projects/p1/graph', '/projects/p1/graph?task=T-1', '/projects']);
    expect(s.projectAddress('p2')).toBe('/projects/p2');
  });

  it('another workspace in the browser: the page it showed last here, else its landing page; the same, nothing', () => {
    const s = new DashboardState();
    f.address = '/projects/p1';
    s.openWorkspace('default');
    expect(f.went).toEqual([]);
    s.openWorkspace('work');
    expect(f.went.at(-1)).toEqual(['/w/work', undefined]);
    s.workspace = 'work';
    f.address = '/w/work/projects/w1';
    s.openWorkspace('default');
    expect(f.went.at(-1)?.[0]).toBe('/projects/p1');
  });

  it('left from the Workspaces screen, a workspace is come back to on the page before it, never the screen (ATM-907)', () => {
    const s = new DashboardState();
    // default's project, then its Workspaces screen, from which work is opened
    f.address = '/projects/p1';
    s.openWorkspace('work');
    s.workspace = 'work';
    f.address = '/w/work/workspaces?w=default';
    s.openWorkspace('default');
    expect(f.went.at(-1)?.[0]).toBe('/projects/p1');
    // A workspace only ever left from the screen: its landing page
    s.workspace = 'default';
    f.address = '/workspaces?w=home';
    s.openWorkspace('home');
    s.workspace = 'home';
    f.address = '/w/home/workspaces?w=work';
    s.openWorkspace('work');
    expect(f.went.at(-1)?.[0]).toBe('/w/work');
  });

  it('another workspace in the app, tabs per workspace: its own tabs, the one left keeping its scroll (ATM-842)', () => {
    f.inApp = true;
    f.appTabs.perWorkspace = true;
    const s = new DashboardState();
    s.openWorkspace('work');
    expect(f.appTabs.switchTo).toHaveBeenCalledWith('work');
    expect(f.did).toEqual(['rememberScroll', 'showTab']);
    f.appTabs.switchTo.mockReturnValue(null);
    s.openWorkspace('home');
    expect(f.did).toEqual(['rememberScroll', 'showTab', 'rememberScroll']);
  });

  it('a project as a workspace lists it: the one shown’s list, another’s as last kept', async () => {
    const s = new DashboardState();
    await s.loader.load();
    expect(s.projectIn('default', 'p1')).toEqual(project('p1'));
    f.keptProjects.mockReturnValue({ projects: [project('w1')], remote: [], validators: {} });
    expect(s.projectIn('work', 'w1')).toEqual(project('w1'));
    expect(f.keptProjects).toHaveBeenCalledWith('work');
    f.keptProjects.mockReturnValue(null);
    expect(s.projectIn('home', 'w1')).toBeUndefined();
  });

  it('the Workspaces screen as its one tab, as Settings (ATM-964), on the workspace shown or where asked; the workspaces read again', async () => {
    f.pages = [];
    f.address = '/w/work/projects/p1';
    const s = new DashboardState();
    s.workspace = 'work';
    s.openWorkspaces();
    s.openWorkspaces({ draft: true });
    expect(f.pages).toEqual(['/w/work/workspaces?w=work workspaces', '/w/work/workspaces?draft workspaces']);
    f.loadWorkspaces.mockResolvedValue({ workspaces: [{ id: 'default' }, { id: 'x' }], recent: 'default' });
    await s.loader.reloadWorkspaces();
    expect(s.workspaces.map((w) => w.id)).toEqual(['default', 'x']);
  });
});

describe('the archive', () => {
  it('loaded once wanted, then with each load, conditionally; included, it is wanted', async () => {
    const s = new DashboardState();
    await s.loader.load();
    s.setIncludeArchived(true);
    s.loader.wantArchive();
    await settle();
    expect(f.loadArchive).toHaveBeenCalledTimes(1);
    expect(f.loadArchive).toHaveBeenCalledWith('p1', 'the browser’s fetch', undefined);
    expect([s.archiveLoaded, s.archivedCount, s.includeArchived]).toEqual([true, 1, true]);
    expect(s.archive.map((t) => t.id)).toEqual(['T-0']);
    await s.loader.reload();
    expect(f.loadArchive).toHaveBeenLastCalledWith('p1', 'the browser’s fetch', { etag: '"a"' });
  });

  it('a project that keeps none (sidedb, ATM-1216) counts none, whatever its meta says, and is never asked for one', async () => {
    const s = new DashboardState();
    s.includeArchived = true;
    f.loadTasks.mockResolvedValueOnce(
      answered(loaded('One', [task('T-1')], { archive: 'not_needed', meta: { project: 'One', archived: 7 } })),
    );
    await s.loader.load();
    expect([s.archiveMode, s.archivedCount, s.includeArchived]).toEqual(['not_needed', 0, false]);
    s.setIncludeArchived(true);
    await settle();
    expect(s.includeArchived).toBe(false);
    expect(f.loadArchive).not.toHaveBeenCalled();
    // A project that keeps one again: its count, and the archive asked for when included
    f.loadTasks.mockResolvedValueOnce(
      answered(loaded('One', [task('T-1')], { meta: { project: 'One', archived: 7 } })),
    );
    await s.loader.reload();
    expect([s.archiveMode, s.archivedCount]).toEqual(['kept', 7]);
    s.setIncludeArchived(true);
    await settle();
    expect(f.loadArchive).toHaveBeenCalledTimes(1);
  });

  it('a failure is logged; with no project, nothing is asked', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    new DashboardState().loader.wantArchive();
    expect(f.loadArchive).not.toHaveBeenCalled();
    const s = new DashboardState();
    await s.loader.load();
    f.loadArchive.mockRejectedValueOnce(new Error('no'));
    s.loader.wantArchive();
    await settle();
    expect(logged).toHaveBeenCalledWith('Loading the archive failed:', expect.any(Error));
  });
});

describe('what the page offers to update (update-offer.svelte.ts)', () => {
  it('asked again on every load the server answers; the app’s update only looked for in the app', async () => {
    const s = new DashboardState();
    await s.loader.load();
    await settle();
    expect(f.updateChecks).toEqual(['server', 'app']);
    expect(f.offers.at(-1)?.()).toBe(false);
    await s.loader.reload();
    await settle();
    expect(f.updateChecks).toEqual(['server', 'app', 'server', 'app']);
    f.inApp = true;
    new DashboardState();
    expect(f.offers.at(-1)?.()).toBe(true);
  });
});

describe('preferences', () => {
  it.each([
    ['setAutoRefresh', false, 'autoRefresh', false],
    ['setAutoRefreshSeconds', 30, 'autoRefreshSeconds', 30],
    ['setModePref', 'dark', 'mode', 'dark'],
    ['setTheme', 'nope', 'theme', 'default'],
    ['setDocStyle', 'nope', 'docStyle', 'github'],
    ['setDocSize', 'large', 'docSize', 'large'],
    ['setBoardGroupByProject', true, 'boardGroupByProject', true],
    ['setBoardScope', 'all', 'boardScope', 'all'],
    ['setBoardQuery', 'x', 'boardQuery', 'x'],
    ['setOverviewActiveOnly', false, 'overviewActiveOnly', false],
    ['setNeedsYouBadge', false, 'needsYouBadge', false],
    ['setNeedsYouNotify', false, 'needsYouNotify', false],
    ['setNeedsYouTitle', false, 'needsYouTitle', false],
    ['setNeedsYouTab', false, 'needsYouTab', false],
    ['setSidebarTabSize', 'card', 'sidebarTabSize', 'card'],
    ['setSidebarTabSize', 'huge', 'sidebarTabSize', 'minimal'],
  ] as const)('%s(%j) is kept as %s', (method, value, key, kept) => {
    const s = new DashboardState() as unknown as Record<string, (v: unknown) => void>;
    s[method](value);
    expect(f.prefs[key]).toEqual(kept);
  });

  it('what counts as needing you (ATM-1094): a part changed, the rest kept, the whole choice kept', () => {
    const s = new DashboardState();
    expect(s.needsYouChoice).toEqual(EVERY_KIND);
    s.setNeedsYouChoice({ blocked: false });
    s.setNeedsYouChoice({ active_sprint_only: true });
    const chosen = { ...EVERY_KIND, blocked: false, active_sprint_only: true };
    expect([s.needsYouChoice, f.prefs.needsYouChoice]).toEqual([chosen, chosen]);
    // As kept, read again; a malformed part as its default
    f.prefs.needsYouChoice = { ...chosen, review: 'no' };
    expect(new DashboardState().needsYouChoice).toEqual({ ...chosen, review: true });
  });

  it('the sidebar toggled is kept', () => {
    const s = new DashboardState();
    s.toggleSidebar();
    expect([s.sidebarOpen, f.prefs.sidebarOpen]).toEqual([false, false]);
  });

  it('a project’s color picked, or its own again; the projects the Omniboard leaves out, a step and kept', () => {
    const s = new DashboardState();
    s.pickProjectColor('a', 2);
    s.pickProjectColor('b', 1);
    s.pickProjectColor('a', null);
    expect(f.prefs.projectColors).toEqual({ b: 1 });
    f.address = '/board';
    s.setBoardHidden(['x']);
    expect([f.prefs.boardHidden, f.went.at(-1)?.[0]]).toEqual([['x'], '/board?hide=x']);
  });

  it('what’s new is unseen for a newer version; opened, this version is the one seen', () => {
    f.prefs = { lastSeenVersion: '1.1.0' };
    const s = new DashboardState();
    expect(s.releaseNotesUnseen).toBe(true);
    s.openWhatsNew();
    expect([s.whatsNewOpen, s.releaseNotesUnseen, f.prefs.lastSeenVersion]).toEqual([true, false, '1.2.0']);
    s.closeWhatsNew();
    expect(new DashboardState().releaseNotesUnseen).toBe(false);
    // No storage, or no version: never
    f.storage = false;
    f.prefs = {};
    expect(new DashboardState().releaseNotesUnseen).toBe(false);
  });

  it('a dialog opens and closes, no step in any history', () => {
    const s = new DashboardState();
    s.openDialog('agents');
    expect(s.dialog).toBe('agents');
    s.closeDialog();
    expect([s.dialog, f.went]).toEqual([null, []]);
  });

  it('Settings and Help open as their one tab, on the section or topic asked for, in the workspace shown (ATM-964)', () => {
    f.pages = [];
    f.address = '/w/work/projects/p1';
    const s = new DashboardState();
    s.openSettings();
    s.openSettings('about');
    s.openHelp();
    s.openHelp('the-skills');
    expect(f.pages).toEqual([
      '/w/work/settings settings',
      '/w/work/settings/about settings',
      '/w/work/help help',
      '/w/work/help?topic=the-skills help',
    ]);
  });
});
