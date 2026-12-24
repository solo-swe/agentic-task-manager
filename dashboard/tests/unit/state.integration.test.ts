import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setApiWorkspace } from '../../src/lib/api/workspace';
import { useTabHistory } from '../../src/lib/navigation';
import { DashboardState } from '../../src/lib/state.svelte';
import standard from '../fixtures/standard.json';
import { asTally, asTaskViews, v1Tasks } from './api.helpers';

// The dashboard's state (lib/state.svelte.ts) with every module under it together: the loaders, navigation, the view
// store, the preferences, the client layer, against a fake atm serve (fetch stubbed) on a real page. Its own unit
// tests, every collaborator faked: state.test.ts

const ok = (body: unknown) => Promise.resolve(new Response(JSON.stringify(body)));
const project = (id: string, missing = false) => ({ id, name: id, path: `/${id}`, missing, summary: null });
const PROJECTS = { projects: [project('p1')] };
/** The statuses the next project-list requests fail with, in order (failProjects) */
let projectFailures: number[] = [];
/** The next request for the project list fails with `status` */
const failProjects = (status: number) => projectFailures.push(status);
/** Plays atm serve: the workspaces (`default` alone), the project list, and the standard fixture as each project's
 * tasks and files */
const server = (projects: unknown = PROJECTS, data: { meta?: unknown; tasks?: unknown[] } = standard) =>
  vi.fn((url: string) => {
    const path = String(url);
    if (path.startsWith('/api/v2/workspaces'))
      return ok({ workspaces: [{ id: 'default', projects: 1 }], recent: 'default' });
    const failure = path.startsWith('/api/projects') ? projectFailures.shift() : undefined;
    if (failure) return Promise.resolve(new Response('nope', { status: failure }));
    // The tally of the same tasks (ATM-1221), which a view brought back is checked against
    if (path.endsWith('/tally')) return ok(asTally(data));
    return ok(path.startsWith('/api/projects') ? projects : path.startsWith('/api/v1/') ? asTaskViews(data) : data);
  });
/** A project with task keys (ADR-007): UUIDs stored, keys shown, ATM now and T before */
const U1 = '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a51';
const U2 = '0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a52';
const KEYED = {
  meta: { project: 'Keyed', id: 'p3', format: 2, key: 'ATM', key_history: ['T'] },
  tasks: [
    { id: U1, key: 'ATM-1', number: 1, key_final: true, name: 'One', type: 'feature', status: 'todo' },
    {
      id: U2,
      key: 'ATM-2',
      number: 2,
      key_final: false,
      aliases: ['ATM-9'],
      name: 'Two',
      type: 'feature',
      status: 'todo',
    },
  ],
};

describe('DashboardState', () => {
  let fetchMock: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    fetchMock = server();
    vi.stubGlobal('fetch', fetchMock);
    // A load with one project moves the address to it (T-429): each test starts on the landing page
    history.replaceState(null, '', '/');
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
    projectFailures = [];
  });

  it('starts empty and unloaded', () => {
    const s = new DashboardState();
    expect(s.loaded).toBe(false);
    expect(s.tasks).toEqual([]);
    expect(s.projectName).toBe('Task Dashboard');
  });

  it('loads tasks', async () => {
    const s = new DashboardState();
    await s.loader.load();
    expect(s.loaded).toBe(true);
    expect(s.loader.loadError).toBeNull();
    expect(s.tasks).toHaveLength(12);
    expect(s.taskMap.get('T-004')?.name).toBe('User login');
    expect(s.projectName).toBe('Standard Project');
    expect(s.filtered).toHaveLength(12);
  });

  describe('pages', () => {
    afterEach(() => {
      history.replaceState(null, '', '/');
      localStorage.clear();
    });
    // What the page loads (the server's whoami is asked alongside, for the "new version" notice, and the workspaces
    // before it, for `/` and the switcher)
    const urls = () =>
      fetchMock.mock.calls
        .map(([url]) => String(url).split('?')[0])
        .filter((u) => u !== '/__atm/whoami' && u !== '/api/v2/workspaces');

    it('`/` opens the workspace opened last, on its own routes; switching starts the other afresh (ADR-003 §5)', async () => {
      const other = server();
      fetchMock = vi.fn((url: string) => {
        const path = String(url);
        if (path === '/api/v2/workspaces')
          return ok({
            workspaces: [
              { id: 'default', projects: 1 },
              { id: 'work', projects: 1 },
            ],
            recent: 'work',
          });
        if (path.startsWith('/api/v2/workspaces/work/projects?') || path === '/api/v2/workspaces/work/projects')
          return ok({ projects: [project('w1')] });
        if (path.endsWith('/tally')) return ok(asTally(standard));
        if (path.startsWith('/api/v2/workspaces/work/'))
          return ok(path.includes('/tasks') ? asTaskViews(standard) : standard);
        return other(url);
      });
      vi.stubGlobal('fetch', fetchMock);
      try {
        const s = new DashboardState();
        await s.loader.load();
        expect(location.pathname).toBe('/w/work/projects/w1');
        expect([s.workspace, s.projectId]).toEqual(['work', 'w1']);
        expect(s.workspaces.map((w) => w.id)).toEqual(['default', 'work']);
        expect(urls()).toEqual([
          '/api/v2/workspaces/work/projects',
          '/api/v2/workspaces/work/projects/w1/tasks',
          '/api/v2/workspaces/work/projects/w1/claims',
          '/api/v2/workspaces/work/projects/w1/worktrees',
          '/api/v2/workspaces/work/projects/w1/tally',
          '/api/v2/workspaces/work/projects/w1/stats',
          '/api/v2/workspaces/work/projects/w1/sync',
        ]);
        s.openWorkspace('default');
        expect(location.pathname).toBe('/');
        await s.loader.reload();
        expect([s.workspace, s.projectId, location.pathname]).toEqual(['default', 'p1', '/projects/p1']);
        // Back to work: the page it showed, not default's page under work's address
        s.openWorkspace('work');
        expect(location.pathname).toBe('/w/work/projects/w1');
        await s.loader.reload();
        s.openWorkspace('default');
        expect(location.pathname).toBe('/projects/p1');
      } finally {
        setApiWorkspace('default');
      }
    });

    it('with one project, loads the project list, then its tasks (v1) and its files from p/<id>/', async () => {
      fetchMock = server({ projects: [project('gone', true), project('p2')] });
      vi.stubGlobal('fetch', fetchMock);
      const s = new DashboardState();
      await s.loader.load();
      expect(s.route).toEqual({ page: 'project', id: 'p2' });
      expect(s.projectId).toBe('p2');
      // with its tally (ATM-1221), and its stats, atm's figures (ATM-722), and how its syncing has gone (ATM-1215)
      expect(urls()).toEqual([
        '/api/projects',
        v1Tasks('p2'),
        '/p/p2/claims.json',
        '/p/p2/worktrees.json',
        '/api/v1/projects/p2/tally',
        '/api/v1/projects/p2/stats',
        '/api/v1/projects/p2/sync',
      ]);
    });

    it('the tasks never wait for the stats: they show while atm still works the figures out; the figures follow', async () => {
      const answering = server({ projects: [project('p2')] });
      let answerStats: (r: Response) => void = () => {};
      fetchMock = vi.fn((url: string) =>
        String(url).endsWith('/stats') ? new Promise<Response>((resolve) => (answerStats = resolve)) : answering(url),
      );
      vi.stubGlobal('fetch', fetchMock);
      const s = new DashboardState();
      await s.loader.load();
      expect(s.loaded).toBe(true);
      expect(s.tasks.length).toBeGreaterThan(0);
      expect(s.stats).toBeNull();
      answerStats(new Response(JSON.stringify({ progress: { archived: 0 } }), { status: 200 }));
      await vi.waitFor(() => expect(s.stats).toEqual({ progress: { archived: 0 } }));
    });

    it('with several, lands on the overview without opening a project; it reads every project’s tasks', async () => {
      fetchMock = server({ projects: [project('p2'), project('p3')] });
      vi.stubGlobal('fetch', fetchMock);
      const s = new DashboardState();
      await s.loader.load();
      expect(s.route).toEqual({ page: 'overview' });
      expect([s.loaded, s.loader.loadError, s.projectsLoaded]).toEqual([false, null, true]);
      // For the overview's views across projects (T-333, T-328): each project's tasks, archive (T-355) and claims, no
      // project opened
      expect(urls()[0]).toBe('/api/projects');
      expect(urls().slice(1).sort()).toEqual([
        v1Tasks('p2'),
        v1Tasks('p2'), // ?archived=true: the archive (T-372)
        v1Tasks('p3'),
        v1Tasks('p3'),
        '/p/p2/claims.json',
        '/p/p3/claims.json',
      ]);
      expect(s.projectSources.map((p) => p.project.id)).toEqual(['p2', 'p3']);
    });

    it('/projects/<id> picks one; moving to another switches project and restores that one’s view', async () => {
      fetchMock = server({ projects: [project('p2'), project('p3')] });
      vi.stubGlobal('fetch', fetchMock);
      history.replaceState(null, '', '/projects/p3');
      const s = new DashboardState();
      await s.loader.load();
      expect([s.projectId, s.loaded]).toEqual(['p3', true]);
      s.view.query = 'login';
      s.view.save();
      s.showDetail('T-004');

      history.replaceState(null, '', '/projects/p2');
      s.onNavigate();
      await vi.waitFor(() => expect(s.projectId).toBe('p2'));
      await vi.waitFor(() => expect(s.loaded).toBe(true));
      expect([s.detailOpen, s.view.query]).toEqual([false, '']);
      expect(urls()).toContain(v1Tasks('p2'));
    });

    it('a task opened on the Omniboard: its project loaded underneath, the overview still shown (T-411)', async () => {
      fetchMock = server({ projects: [project('p2'), project('p3')] });
      vi.stubGlobal('fetch', fetchMock);
      const s = new DashboardState();
      await s.loader.load();
      await s.openOnBoard('p3', 'T-004');
      expect(s.route).toEqual({ page: 'overview' });
      expect([s.projectId, s.peeking, s.detailOpen, s.detailId]).toEqual(['p3', true, true, 'T-004']);
      // The refresh keeps it open, and the project's data current
      fetchMock.mockClear();
      await s.loader.reload();
      expect(s.detailOpen).toBe(true);
      expect(urls()).toContain(v1Tasks('p3'));
      // Closing ends it: the next refresh loads the overview alone again
      s.closeDetail();
      expect(s.peeking).toBe(false);
      fetchMock.mockClear();
      await s.loader.reload();
      expect(urls().filter((u) => u === v1Tasks('p3'))).toHaveLength(2); // the overview's tasks and archive only
      // The project's page later: its saved view is applied then, as on any first open
      await s.openOnBoard('p3', 'T-004');
      history.replaceState(null, '', '/projects/p3');
      s.onNavigate();
      await vi.waitFor(() => expect(s.loaded).toBe(true));
      expect([s.peeking, s.route]).toEqual([false, { page: 'project', id: 'p3' }]);
    });

    it('a task the Omniboard opens is asked of atm by its reference, over the board, whether its project has it or not', async () => {
      fetchMock = server({ projects: [project('p2'), project('p3')] });
      vi.stubGlobal('fetch', fetchMock);
      const s = new DashboardState();
      await s.loader.load();
      // Whether it names a task is atm's to say when the details read it (ATM-1239): they say it names none
      await s.openOnBoard('p2', 'T-999');
      expect([s.peeking, s.detailOpen, s.detailId]).toEqual([true, true, 'T-999']);
      expect(location.pathname).toBe('/');
    });

    it("a task's address opens its details; closing them takes it out; Back past them closes them (T-429)", async () => {
      fetchMock = server({ projects: [project('p2'), project('p3')] });
      vi.stubGlobal('fetch', fetchMock);
      history.replaceState(null, '', '/projects/p3/list?task=T-004');
      const s = new DashboardState();
      await s.loader.load();
      expect([s.tab, s.detailOpen, s.detailId]).toEqual(['list', true, 'T-004']);
      // Closing them: no new history entry
      const length = history.length;
      s.closeDetail();
      expect(location.pathname + location.search).toBe('/projects/p3/list');
      expect(history.length).toBe(length);
      // Opening them is one; another task's replace them
      s.showDetail('T-005');
      expect(location.search).toBe('?task=T-005');
      s.showDetail('T-004');
      expect(location.search).toBe('?task=T-004');
      expect(history.length).toBe(length + 1);
      // Back (to the address without them) closes them, Forward opens them again
      history.replaceState(null, '', '/projects/p3/list');
      s.onNavigate();
      expect(s.detailOpen).toBe(false);
      history.replaceState(null, '', '/projects/p3/list?task=T-005');
      s.onNavigate();
      expect([s.detailOpen, s.detailId]).toEqual([true, 'T-005']);
      // A reference no task has opens its details too, asked of atm, which says it names none (ATM-1239)
      history.replaceState(null, '', '/projects/p3/list?task=T-999');
      s.onNavigate();
      expect([s.detailOpen, s.detailId]).toEqual([true, 'T-999']);
    });

    it("a task's address is asked of atm as it names it, then shows the key atm answers with (ADR-007 §5, ATM-1239)", async () => {
      fetchMock = server({ projects: [project('p3')] }, KEYED);
      vi.stubGlobal('fetch', fetchMock);
      history.replaceState(null, '', '/projects/p3/list?task=t-2');
      const s = new DashboardState();
      await s.loader.load();
      expect([s.detailOpen, s.detailId, location.search]).toEqual([true, 't-2', '?task=t-2']);
      // atm's answer (the details panel's read) names it by its key, in place
      const two = s.taskMap.get(U2)!;
      const one = s.taskMap.get(U1)!;
      s.nameShownTask(two);
      expect(location.search).toBe('?task=ATM-2');
      for (const [ref, task, key] of [
        ['T-1', one, 'ATM-1'],
        ['ATM-9', two, 'ATM-2'],
        [U1, one, 'ATM-1'],
        // The task already open, written another way: its key still in the address
        ['~ATM-2', two, 'ATM-2'],
      ] as const) {
        history.replaceState(null, '', `/projects/p3/list?task=${ref}`);
        s.onNavigate();
        expect(s.detailId).toBe(ref);
        s.nameShownTask(task);
        expect(location.search).toBe(`?task=${key}`);
      }
      // Opening one from the page by its UUID: by its key once atm answers
      s.showDetail(U1);
      s.nameShownTask(one);
      expect(location.search).toBe('?task=ATM-1');
    });

    it('an address that only switches the tab reloads nothing', async () => {
      const s = new DashboardState();
      await s.loader.load();
      fetchMock.mockClear();
      history.replaceState(null, '', '/?view=kanban');
      s.onNavigate();
      expect(fetchMock).not.toHaveBeenCalled();
    });

    it('without a project to show, says how to add one; an unknown project is its own page', async () => {
      vi.stubGlobal('fetch', server({ projects: [project('gone', true)] }));
      const s = new DashboardState();
      await s.loader.load();
      expect([s.route, s.loader.loadError]).toEqual([{ page: 'none' }, null]);
      history.replaceState(null, '', '/projects/nope');
      await s.loader.load();
      expect(s.route).toEqual({ page: 'unknown', id: 'nope' });
    });
  });

  describe('answers out of order (ATM-675, audit D1)', () => {
    afterEach(() => {
      history.replaceState(null, '', '/');
      localStorage.clear();
    });
    const OTHER = {
      meta: { project: 'Other', id: 'other' },
      tasks: [{ id: 'T-1', name: 'Other', type: 'feature', status: 'todo' }],
    };
    /** The server, but the next requests whose URL `holds` matches wait, each until released with a body */
    function holding(base: ReturnType<typeof server>, holds: (url: string) => boolean) {
      const waiting: ((body: unknown) => void)[] = [];
      const fn = vi.fn((url: string) => {
        if (!holds(String(url))) return base(url);
        return new Promise<Response>((answer) => waiting.push((body) => answer(new Response(JSON.stringify(body)))));
      });
      return { fn, waiting };
    }
    const tasksOf = (id: string) => (url: string) => url.startsWith(v1Tasks(id)) && !url.includes('archived');

    it("project A's answer coming after B is shown changes nothing", async () => {
      const held = holding(server({ projects: [project('p2'), project('p3')] }), tasksOf('p3'));
      vi.stubGlobal('fetch', held.fn);
      history.replaceState(null, '', '/projects/p3');
      const s = new DashboardState();
      const first = s.loader.load();
      await vi.waitFor(() => expect(held.waiting).toHaveLength(1));
      history.replaceState(null, '', '/projects/p2');
      s.onNavigate();
      await vi.waitFor(() => expect([s.projectId, s.loaded]).toEqual(['p2', true]));
      held.waiting[0](asTaskViews(OTHER));
      await first;
      expect([s.projectId, s.projectName, s.tasks.length]).toEqual(['p2', 'Standard Project', 12]);
    });

    it("an older poll's answer coming after a newer one's changes nothing", async () => {
      const s = new DashboardState();
      await s.loader.load();
      let holdNext = true;
      const held = holding(server(), (url) => tasksOf('p1')(url) && holdNext && !(holdNext = false));
      vi.stubGlobal('fetch', held.fn);
      const older = s.loader.reload();
      await vi.waitFor(() => expect(held.waiting).toHaveLength(1));
      await s.loader.reload(); // the newer one: the server's answer now
      expect(s.projectName).toBe('Standard Project');
      held.waiting[0](asTaskViews(OTHER));
      await older;
      expect([s.projectName, s.tasks.length]).toEqual(['Standard Project', 12]);
    });

    it('a poll waits while a load is still out; a reload asked for goes ahead', async () => {
      const s = new DashboardState();
      await s.loader.load();
      const held = holding(server(), tasksOf('p1'));
      vi.stubGlobal('fetch', held.fn);
      const out = s.loader.reload();
      await vi.waitFor(() => expect(held.waiting).toHaveLength(1));
      s.loader.poll();
      await new Promise((r) => setTimeout(r, 0));
      expect(held.waiting).toHaveLength(1);
      const asked = s.loader.reload();
      await vi.waitFor(() => expect(held.waiting).toHaveLength(2));
      for (const answer of held.waiting) answer(asTaskViews(standard));
      await Promise.all([out, asked]);
      // The tick was covered by the reload asked after it: nothing more asked
      await new Promise((r) => setTimeout(r, 0));
      expect(held.waiting).toHaveLength(2);
      // Nothing out: the next poll asks
      s.loader.poll();
      await vi.waitFor(() => expect(held.waiting).toHaveLength(3));
      held.waiting[2](asTaskViews(standard));
    });

    it('a tick a load still out made wait is done once that load is over, however many came (ATM-781)', async () => {
      const s = new DashboardState();
      await s.loader.load();
      const held = holding(server(), tasksOf('p1'));
      vi.stubGlobal('fetch', held.fn);
      const out = s.loader.reload();
      await vi.waitFor(() => expect(held.waiting).toHaveLength(1));
      s.loader.poll();
      s.loader.poll();
      s.loader.poll();
      await new Promise((r) => setTimeout(r, 0));
      expect(held.waiting).toHaveLength(1);
      held.waiting[0](asTaskViews(standard));
      await out;
      // One reload for the ticks missed, not three
      await vi.waitFor(() => expect(held.waiting).toHaveLength(2));
      held.waiting[1](asTaskViews(standard));
      await new Promise((r) => setTimeout(r, 0));
      expect(held.waiting).toHaveLength(2);
    });

    it("project A's archive coming after B is shown is not B's", async () => {
      const archiveOf = (id: string) => (url: string) => url.startsWith(v1Tasks(id)) && url.includes('archived');
      const held = holding(server({ projects: [project('p2'), project('p3')] }), archiveOf('p3'));
      vi.stubGlobal('fetch', held.fn);
      history.replaceState(null, '', '/projects/p3');
      const s = new DashboardState();
      await s.loader.load();
      s.loader.wantArchive();
      await vi.waitFor(() => expect(held.waiting).toHaveLength(1));
      history.replaceState(null, '', '/projects/p2');
      s.onNavigate();
      await vi.waitFor(() => expect([s.projectId, s.loaded]).toEqual(['p2', true]));
      held.waiting[0]({ ...asTaskViews(OTHER), archived: true });
      await new Promise((r) => setTimeout(r, 0));
      expect([s.archive, s.archiveLoaded]).toEqual([[], false]);
    });
  });

  it('keeps showing the same project across reloads', async () => {
    const s = new DashboardState();
    await s.loader.load();
    fetchMock.mockClear();
    await s.loader.reload();
    expect(fetchMock.mock.calls.map(([url]) => String(url))).toContain(v1Tasks('p1'));
  });

  it('records an initial load failure', async () => {
    failProjects(404);
    const s = new DashboardState();
    await s.loader.load();
    expect(s.loaded).toBe(false);
    expect(s.loader.loadError).toBe('HTTP 404');
  });

  it('keeps current data when a reload fails', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const s = new DashboardState();
    await s.loader.load();
    failProjects(500);
    await s.loader.reload();
    expect(s.tasks).toHaveLength(12);
    expect(s.loader.loadError).toBeNull();
    expect(error).toHaveBeenCalledWith('Reload failed:', expect.any(Error));
  });

  it('a successful reload replaces data and clears a load error', async () => {
    failProjects(404);
    const s = new DashboardState();
    await s.loader.load();
    await s.loader.reload();
    expect(s.loaded).toBe(true);
    expect(s.loader.loadError).toBeNull();
    expect(s.tasks).toHaveLength(12);
  });

  it('shows the reloading flag for 400ms', async () => {
    vi.useFakeTimers();
    const s = new DashboardState();
    await s.loader.reload();
    expect(s.loader.reloading).toBe(true);
    vi.advanceTimersByTime(400);
    expect(s.loader.reloading).toBe(false);
  });

  it('filters', async () => {
    const s = new DashboardState();
    await s.loader.load();
    s.view.toggleFilter('sprint', 'Phase 1');
    expect(s.filtered.map((t) => t.id)).toEqual(['T-004', 'T-005', 'T-006', 'T-007']);
    s.view.toggleFilter('sprint', 'all');
    expect(s.filtered).toHaveLength(12);
  });

  it('opens and closes the detail panel, for any reference: atm says whether it names a task (ATM-1239)', async () => {
    const s = new DashboardState();
    await s.loader.load();
    s.showDetail('T-999');
    expect([s.detailId, s.detailOpen]).toEqual(['T-999', true]);
    s.showDetail('T-004');
    expect([s.detailId, s.detailOpen]).toEqual(['T-004', true]);
    s.closeDetail();
    expect([s.detailId, s.detailOpen]).toEqual(['T-004', false]);
  });
});

describe('DashboardState auto-refresh preference', () => {
  beforeEach(() => localStorage.clear());

  it('is on every 5 seconds by default', () => {
    const s = new DashboardState();
    expect([s.autoRefresh, s.autoRefreshSeconds]).toEqual([true, 5]);
  });

  it('remembers the choice and interval for the next session', () => {
    const first = new DashboardState();
    first.setAutoRefresh(false);
    first.setAutoRefreshSeconds(30);
    const next = new DashboardState();
    expect([next.autoRefresh, next.autoRefreshSeconds]).toEqual([false, 30]);
  });
});

describe('DashboardState update notice', () => {
  let held = 'b2';
  beforeEach(() => {
    localStorage.clear();
    history.replaceState(null, '', '/');
    held = 'b2';
    // This page is build b1 (its build tag, all a fake page answers); the server's whoami says which build it holds now
    vi.stubGlobal('document', {
      querySelector: (selector: string) => (selector === 'meta[name="atm-dashboard-build"]' ? { content: 'b1' } : null),
    });
    const files = server();
    const whoami = () => ok({ atm: true, build: held });
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string) => (url === '/__atm/whoami' ? whoami() : files(url))),
    );
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  /** A poll, then the whoami check it starts in the background. */
  async function poll(s: DashboardState) {
    await s.loader.load();
    await new Promise((resolve) => setTimeout(resolve, 0));
  }

  it('dismissing a build keeps it away after a reload and in other tabs; another build brings it back', async () => {
    const s = new DashboardState();
    await poll(s);
    expect(s.updates.newVersionReady).toBe(true);
    s.updates.dismissNewVersion();
    expect(s.updates.newVersionReady).toBe(false);
    await poll(s);
    expect(s.updates.newVersionReady).toBe(false);

    const reloaded = new DashboardState(); // a reload, or another tab
    await poll(reloaded);
    expect(reloaded.updates.newVersionReady).toBe(false);

    held = 'b3';
    await poll(reloaded);
    expect(reloaded.updates.newVersionReady).toBe(true);
  });

  it('dismissed in another tab: this one hides it on its next check', async () => {
    const s = new DashboardState();
    const other = new DashboardState();
    await poll(s);
    await poll(other);
    expect([s.updates.newVersionReady, other.updates.newVersionReady]).toEqual([true, true]);
    other.updates.dismissNewVersion();
    await poll(s);
    expect(s.updates.newVersionReady).toBe(false);
  });

  it('without storage, dismissing still holds for this page', async () => {
    const s = new DashboardState();
    await poll(s);
    vi.spyOn(localStorage, 'setItem').mockImplementation(() => {
      throw new Error('blocked');
    });
    s.updates.dismissNewVersion();
    await poll(s);
    expect(s.updates.newVersionReady).toBe(false);
    vi.restoreAllMocks();
  });

  it('a failed check leaves the notice as it was', async () => {
    const s = new DashboardState();
    await poll(s);
    expect(s.updates.newVersionReady).toBe(true);
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.reject(new TypeError('offline'))),
    );
    await poll(s);
    expect(s.updates.newVersionReady).toBe(true);
  });
});

// ATM-894: each tab's view of a project, kept for the window's session; the filters and search in the address win
describe('DashboardState: the tab’s view', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    history.replaceState(null, '', '/');
    vi.stubGlobal('fetch', server());
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    useTabHistory(null);
  });

  async function changeEverything() {
    const s = new DashboardState();
    await s.loader.load();
    s.view.toggleFilter('type', 'feature');
    s.view.query = 'login';
    s.selectTab('agents');
    s.view.kanbanGroupBySprint = true;
    s.view.kanbanShowSkipped = true;
    s.view.kanbanShowAllDone = true;
    s.view.progressSprint = 'Phase 1';
    s.view.graphFiltered = 'dim';
    s.view.graphView = { k: 2, x: 10, y: 20 };
    s.view.agentsWindow = { start: 1000, end: 400_000, followEnd: true };
    s.view.agentsLive = true;
    s.view.activityRange = { preset: 'week' };
    s.view.save();
    return s;
  }

  it('brings back every selection over a reload (the session’s); the page is the address’s, the Kanban without one (ATM-902)', async () => {
    const first = await changeEverything();
    history.replaceState(null, '', '/');
    const next = new DashboardState();
    await next.loader.load();
    expect({ ...next.view.snapshot(), tab: 'agents' }).toEqual(first.view.snapshot());
    expect(next.tab).toBe('kanban');
    expect([...next.view.filters.type]).toEqual(['feature']);
    // Nothing kept in the browser's storage: a restart opens on the defaults
    const keys = Array.from({ length: localStorage.length }, (_, i) => localStorage.key(i) ?? '');
    expect(keys.filter((k) => k.includes(':view:'))).toEqual([]);
  });

  it('a page in the address wins over the one kept', async () => {
    await changeEverything();
    history.replaceState(null, '', '/?view=kanban');
    const next = new DashboardState();
    await next.loader.load();
    expect(next.tab).toBe('kanban');
    expect(next.view.query).toBe('login');
  });

  it('another tab has its own: the defaults, not this one’s', async () => {
    await changeEverything();
    useTabHistory({ active: 't2', push() {}, replace() {}, go: () => null, canGo: () => false, entry: () => null });
    history.replaceState(null, '', '/');
    const other = new DashboardState();
    await other.loader.load();
    expect(other.view.query).toBe('');
    expect(other.view.filters.type.size).toBe(0);
    expect([other.view.kanbanShowAllDone, other.view.agentsWindow, other.view.graphView]).toEqual([false, null, null]);
  });

  it('the filters and search the address names win over the tab’s, unknown values dropped', async () => {
    await changeEverything();
    history.replaceState(null, '', '/?view=kanban&sprint=all&status=blocked&status=nope&q=auth');
    const next = new DashboardState();
    await next.loader.load();
    expect([...next.view.filters.status]).toEqual(['blocked']);
    expect(next.view.filters.type.size).toBe(0);
    expect(next.view.filters.sprint.size).toBe(0);
    expect(next.view.query).toBe('auth');
  });

  it('a project’s view kept in the browser’s storage by an older atm is ignored and removed', async () => {
    localStorage.setItem('atm-dashboard:view:id:abc', JSON.stringify({ query: 'old', filters: { type: ['feature'] } }));
    const s = new DashboardState();
    await s.loader.load();
    expect(s.view.query).toBe('');
    expect(s.view.filters.type.size).toBe(0);
    expect(localStorage.getItem('atm-dashboard:view:id:abc')).toBeNull();
  });
});

describe('DashboardState appearance', () => {
  beforeEach(() => localStorage.clear());

  it('remembers mode and theme per browser; unknown themes fall back to Default', () => {
    const first = new DashboardState();
    first.setModePref('dark');
    first.setTheme('nord');
    const next = new DashboardState();
    expect([next.modePref, next.mode, next.theme]).toEqual(['dark', 'dark', 'nord']);
    next.setTheme('vaporwave');
    expect(next.theme).toBe('default');
  });

  it('remembers the document style; none chosen, or an unknown one, is GitHub (T-404, ATM-706)', () => {
    const first = new DashboardState();
    expect(first.docStyle).toBe('github');
    first.setDocStyle('docs');
    expect(new DashboardState().docStyle).toBe('docs');
    // The theme's own page, once chosen, stays chosen
    first.setDocStyle('auto');
    expect(new DashboardState().docStyle).toBe('auto');
    first.setDocStyle('terminal');
    expect(new DashboardState().docStyle).toBe('github');
  });

  it('remembers the text size; an unknown one is Medium (ATM-691)', () => {
    const first = new DashboardState();
    expect(first.docSize).toBe('medium');
    first.setDocSize('huge');
    expect(new DashboardState().docSize).toBe('huge');
    first.setDocSize('gigantic');
    expect(new DashboardState().docSize).toBe('medium');
  });
});
