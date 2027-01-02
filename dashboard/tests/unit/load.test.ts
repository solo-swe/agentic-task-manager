import { afterEach, describe, expect, it, vi } from 'vitest';
import { projectsUrl, searchUrl, v1DocumentUrl, v1FileUrl, v1TasksUrl } from '../../src/lib/api/http';
import { setApiWorkspace } from '../../src/lib/api/workspace';
import {
  DEFAULT_PROJECT_NAME,
  findTasks,
  loadGraphPage,
  loadKanban,
  loadProgressPage,
  loadListGroups,
  loadTaskPage,
  loadArchive,
  loadProject,
  loadProjects,
  loadTasks,
  loadWorkspaces,
  newBuildReady,
  parseTasksFile,
  problemCount,
  projectFileUrl,
  remoteFrom,
  remoteLabel,
  searchProjects,
  serverBuild,
} from '../../src/lib/load';
import archive from '../fixtures/archive.json';
import standard from '../fixtures/standard.json';
import noMeta from '../fixtures/no-meta.json';
import { asTaskViews, v1Tasks } from './api.helpers';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';

const jsonResponse = (body: unknown, status = 200) =>
  new Response(typeof body === 'string' ? body : JSON.stringify(body), { status });

describe('problemCount', () => {
  it('the file’s own problems and its tasks’ as atm’s tally counts them; none of the tasks’ before it comes', () => {
    const tally = { working: { problems: 3 }, archived: { problems: 9 } } as never;
    expect(problemCount(['a', 'b'], tally)).toBe(5);
    expect(problemCount(['a'], null)).toBe(1);
    expect(problemCount([], null)).toBe(0);
  });
});

describe('parseTasksFile', () => {
  it('indexes tasks by id and reads the project name', () => {
    const { tasks, taskMap, projectName } = parseTasksFile(standard);
    expect(tasks).toHaveLength(12);
    expect(taskMap.get('T-004')?.name).toBe('User login');
    expect(projectName).toBe('Standard Project');
  });

  it('falls back without meta or tasks', () => {
    expect(parseTasksFile(noMeta).projectName).toBe(DEFAULT_PROJECT_NAME);
    expect(parseTasksFile({ meta: { project: '' } }).projectName).toBe(DEFAULT_PROJECT_NAME);
    expect(parseTasksFile({}).tasks).toEqual([]);
  });

  it('keeps the last task when ids are duplicated', () => {
    const t = { phase: 0, type: 'feature', description: '', status: 'todo' };
    const { taskMap } = parseTasksFile({
      tasks: [
        { ...t, id: 'T-1', name: 'a' },
        { ...t, id: 'T-1', name: 'b' },
      ],
    });
    expect(taskMap.get('T-1')?.name).toBe('b');
  });
});

describe('a new dashboard build on the server', () => {
  it("reads the server's build, version, change API and checkout from __atm/whoami; anything else is unknown", async () => {
    const fetchFn = vi.fn().mockResolvedValue(jsonResponse({ atm: true, build: 'b2', version: '0.48.0', api: '1.0' }));
    expect(await serverBuild(fetchFn)).toEqual({ build: 'b2', version: '0.48.0', api: '1.0', checkout: null });
    expect(fetchFn).toHaveBeenCalledWith('/__atm/whoami', { cache: 'no-store' });
    const branch = vi.fn().mockResolvedValue(jsonResponse({ build: 'b2', checkout: 'main.4499dac' }));
    expect((await serverBuild(branch))?.checkout).toBe('main.4499dac');
    const odd = vi.fn().mockResolvedValue(jsonResponse({ build: 'b2', version: 7, api: 1, checkout: 3 }));
    expect(await serverBuild(odd)).toEqual({ build: 'b2', version: null, api: null, checkout: null });
    expect((await serverBuild(vi.fn().mockResolvedValue(jsonResponse({ build: 'b2', checkout: '' }))))?.checkout).toBe(
      null,
    );
    expect(await serverBuild(vi.fn().mockResolvedValue(jsonResponse('nope', 404)))).toBeNull();
    expect(await serverBuild(vi.fn().mockResolvedValue(jsonResponse({ atm: true })))).toBeNull();
    expect(await serverBuild(vi.fn().mockRejectedValue(new TypeError('offline')))).toBeNull();
  });

  it('is ready only when both builds are known and differ', () => {
    expect(newBuildReady('b1', 'b2')).toBe(true);
    expect(newBuildReady('b1', 'b1')).toBe(false);
    expect(newBuildReady(undefined, 'b2')).toBe(false);
    expect(newBuildReady('b1', null)).toBe(false);
    expect(newBuildReady('b1', 'b2', 'b2')).toBe(false);
    expect(newBuildReady('b1', 'b3', 'b2')).toBe(true);
  });
});

describe('searchProjects (T-261)', () => {
  it('asks api/search past the cache, and keeps only task IDs per project', async () => {
    const fetchFn = vi.fn().mockResolvedValue(jsonResponse({ a1: ['T-1', 2, 'T-3'], b2: 'nope', c3: [] }));
    const found = await searchProjects('a b&c', fetchFn);
    expect(fetchFn).toHaveBeenCalledWith('/api/search?q=a%20b%26c', { cache: 'no-store' });
    expect([...found].map(([id, ids]) => [id, [...ids]])).toEqual([
      ['a1', ['T-1', 'T-3']],
      ['c3', []],
    ]);
    expect((await searchProjects('x', vi.fn().mockResolvedValue(jsonResponse(['nope'])))).size).toBe(0);
  });

  it('throws on a failed request', async () => {
    await expect(searchProjects('x', vi.fn().mockResolvedValue(jsonResponse('no', 500)))).rejects.toThrow(
      '/api/search: HTTP 500',
    );
  });
});

describe('projectFileUrl', () => {
  it("is the file under the project's id, from the server's root", () => {
    expect(projectFileUrl('abcd1234', 'worktrees.json')).toBe('/p/abcd1234/worktrees.json');
    expect(projectFileUrl('a b/c', 'claims.json')).toBe('/p/a%20b%2Fc/claims.json');
  });
});

describe('the workspace’s routes (ADR-003 §5)', () => {
  afterEach(() => setApiWorkspace('default'));

  it("are default's v1 routes, and another workspace's v2 ones", async () => {
    expect([
      projectsUrl(),
      searchUrl(),
      v1TasksUrl('p'),
      v1DocumentUrl('p', 'a b.md'),
      v1FileUrl('p', 'x.png'),
    ]).toEqual([
      '/api/projects',
      '/api/search',
      '/api/v1/projects/p/tasks',
      '/api/v1/projects/p/documents?path=a%20b.md',
      '/api/v1/projects/p/files?path=x.png',
    ]);
    setApiWorkspace('my work');
    const w = '/api/v2/workspaces/my%20work';
    expect([
      projectsUrl(),
      searchUrl(),
      v1TasksUrl('p'),
      v1DocumentUrl('p', 'a.md'),
      v1FileUrl('p', 'x.png'),
      projectFileUrl('p', 'claims.json'),
      projectFileUrl('p', 'worktrees.json'),
    ]).toEqual([
      `${w}/projects`,
      `${w}/search`,
      `${w}/projects/p/tasks`,
      `${w}/projects/p/documents?path=a.md`,
      `${w}/projects/p/files?path=x.png`,
      `${w}/projects/p/claims`,
      `${w}/projects/p/worktrees`,
    ]);
    const fetchFn = vi.fn<typeof fetch>(() =>
      Promise.resolve(jsonResponse({ projects: [{ id: 'p', logo: 'api/v2/workspaces/my%20work/projects/p/logo' }] })),
    );
    const result = await loadProjects(fetchFn);
    expect(fetchFn.mock.calls[0][0]).toBe(`${w}/projects`);
    expect(!result.unchanged && result.projects[0].logo).toBe(`/${w.slice(1)}/projects/p/logo`);
  });
});

describe('loadWorkspaces', () => {
  it('lists the workspaces and the one opened last; anything unexpected, or no route, is `default` alone', async () => {
    const answer = (body: unknown, status = 200) => vi.fn(() => Promise.resolve(jsonResponse(body, status)));
    expect(
      await loadWorkspaces(
        answer({ workspaces: [{ id: 'default', projects: 2 }, { id: 'work' }, { id: '' }, 3], recent: 'work' }),
      ),
    ).toEqual({
      workspaces: [
        { id: 'default', projects: 2 },
        { id: 'work', projects: 0 },
      ],
      recent: 'work',
    });
    const alone = { workspaces: [{ id: 'default', projects: 0 }], recent: 'default' };
    expect(await loadWorkspaces(answer({ workspaces: [{ id: 'default' }], recent: 'gone' }))).toEqual(alone);
    expect(await loadWorkspaces(answer({ workspaces: [{ id: 'work' }] }))).toEqual(alone);
    expect(await loadWorkspaces(answer({ error: 'not found' }, 404))).toEqual(alone);
    expect(await loadWorkspaces(vi.fn(() => Promise.reject(new Error('offline'))))).toEqual(alone);
  });

  it('keeps each workspace’s name, icon and color when they are texts', async () => {
    const answer = (body: unknown) => vi.fn(() => Promise.resolve(jsonResponse(body, 200)));
    const { workspaces } = await loadWorkspaces(
      answer({
        workspaces: [
          { id: 'default', projects: 1 },
          { id: 'work', projects: 2, name: 'Work', icon: 'briefcase', color: 'blue' },
          { id: 'odd', projects: 0, name: 7, icon: '', color: { evil: true } },
        ],
        recent: 'work',
      }),
    );
    expect(workspaces).toEqual([
      { id: 'default', projects: 1 },
      { id: 'work', projects: 2, name: 'Work', icon: 'briefcase', color: 'blue' },
      { id: 'odd', projects: 0 },
    ]);
  });
});

describe('loadProjects', () => {
  const summary = {
    total: 3,
    done: 1,
    skipped: 0,
    percent: 33,
    agents_working: 0,
    needs_you: { review: 0, blocked_on_user: 0 },
    last_activity: null,
    completions_14d: [],
  };

  it('fetches api/projects past the browser cache, conditionally once it has validators', async () => {
    const body = { projects: [{ id: 'abcd1234', name: 'Demo', path: '/x', missing: false, summary }] };
    const fetchFn = vi.fn().mockResolvedValue(new Response(JSON.stringify(body), { headers: { ETag: '"p1"' } }));
    const result = await loadProjects(fetchFn);
    expect(fetchFn).toHaveBeenCalledWith('/api/projects', { cache: 'no-store', headers: {} });
    expect(result).toEqual({
      unchanged: false,
      projects: [{ ...body.projects[0], worktrees: [], logo: null }],
      remote: [],
      validators: { etag: '"p1"' },
      listed: body.projects,
    });
    const again = vi.fn().mockResolvedValue(new Response(null, { status: 304 }));
    expect(await loadProjects(again, { etag: '"p1"' })).toEqual({ unchanged: true });
    expect(again).toHaveBeenCalledWith('/api/projects', { cache: 'no-store', headers: { 'If-None-Match': '"p1"' } });
  });

  it('leaves out entries without an id and fills in what is missing', async () => {
    const body = { projects: [{ name: 'no id' }, { id: '' }, { id: 'x1', missing: 'yes', summary: 'odd' }, null] };
    const result = await loadProjects(vi.fn().mockResolvedValue(jsonResponse(body)));
    expect(!result.unchanged && result.projects).toEqual([
      { id: 'x1', name: 'x1', path: '', missing: false, summary: null, worktrees: [], logo: null },
    ]);
    const empty = await loadProjects(vi.fn().mockResolvedValue(jsonResponse({})));
    expect(!empty.unchanged && empty.projects).toEqual([]);
  });

  it("lists each project's git worktrees, main first, leaving out malformed ones", async () => {
    const worktrees = [
      { path: '/x', branch: 'main', main: true },
      { path: '/x-2', branch: 7, main: 'no' },
      { branch: 'no-path' },
      null,
    ];
    const result = await loadProjects(vi.fn().mockResolvedValue(jsonResponse({ projects: [{ id: 'x1', worktrees }] })));
    expect(!result.unchanged && result.projects[0].worktrees).toEqual([
      { path: '/x', branch: 'main', main: true },
      { path: '/x-2', branch: null, main: false },
    ]);
  });

  it("takes a project's logo only as the server's own p/<id>/logo route, from the root (T-429)", async () => {
    const logos = ['p/x1/logo', 'https://example.com/logo.png', '//evil/logo', 'p/x1/../../logo', 'javascript:x', 7];
    const body = { projects: logos.map((logo, i) => ({ id: `x${i + 1}`, logo })) };
    const result = await loadProjects(vi.fn().mockResolvedValue(jsonResponse(body)));
    expect(!result.unchanged && result.projects.map((p) => p.logo)).toEqual([
      '/p/x1/logo',
      null,
      null,
      null,
      null,
      null,
    ]);
  });

  it('rejects with the HTTP status', async () => {
    await expect(loadProjects(vi.fn().mockResolvedValue(jsonResponse('nope', 404)))).rejects.toThrow('HTTP 404');
  });

  it('lists the remote projects (ATM-1043), leaving out an entry without a machine and filling in what is missing', async () => {
    const remote = [
      {
        machine: 'box',
        machine_name: 'Build box',
        machine_os: 'macos',
        workspace: 'work',
        all: false,
        id: 'atm',
        name: 'ATM',
      },
      { machine: 'box', machine_name: '', machine_os: 'plan9', all: true, id: null, name: null },
      { machine: '', id: 'no-machine' },
      { name: 'no machine either' },
      'odd',
      null,
    ];
    const result = await loadProjects(vi.fn().mockResolvedValue(jsonResponse({ projects: [], remote })));
    expect(!result.unchanged && result.remote).toEqual([
      {
        machine: 'box',
        machineName: 'Build box',
        machineOs: 'macos',
        workspace: 'work',
        all: false,
        id: 'atm',
        name: 'ATM',
      },
      { machine: 'box', machineName: 'box', workspace: 'default', all: true, id: null, name: null },
    ]);
    expect(!result.unchanged && result.remoteListed).toEqual(remote);
    const odd = await loadProjects(vi.fn().mockResolvedValue(jsonResponse({ projects: [], remote: 'odd' })));
    expect(!odd.unchanged && odd.remote).toEqual([]);
  });
});

describe('remoteLabel (ATM-1043)', () => {
  const entry = { machine: 'box', machineName: 'box', workspace: 'work', all: false, id: null, name: null };
  it('is the project’s name, else its ID, else a project; all of a workspace’s by its workspace', () => {
    expect(remoteLabel({ ...entry, id: 'atm', name: 'ATM' })).toBe('ATM');
    expect(remoteLabel({ ...entry, id: 'atm' })).toBe('atm');
    expect(remoteLabel(entry)).toBe('A project');
    expect(remoteLabel({ ...entry, all: true, id: 'ignored' })).toBe('All projects of work');
  });
});

describe('remoteFrom (ATM-1043)', () => {
  it('is no entry for anything but a list', () => {
    expect(remoteFrom(undefined)).toEqual([]);
    expect(remoteFrom({ machine: 'box' })).toEqual([]);
  });
});

describe('loadTasks', () => {
  it("fetches the project's tasks from the v1 route past the browser cache, and keeps its validators", async () => {
    const response = new Response(JSON.stringify(asTaskViews(standard)), {
      headers: { ETag: '"abc"', 'Last-Modified': 'Sat, 24 Oct 2026 10:00:00 GMT' },
    });
    const fetchFn = vi.fn().mockResolvedValue(response);
    const result = await loadTasks('abcd1234', fetchFn);
    expect(fetchFn).toHaveBeenCalledWith(v1Tasks('abcd1234'), { cache: 'no-store', headers: {} });
    expect(result.unchanged).toBe(false);
    if (result.unchanged) return;
    expect(result.loaded.tasks).toHaveLength(12);
    expect(result.loaded.tasks[0]).toEqual({ ...standard.tasks[0], derived: { sprint: 'Phase 0' } });
    expect(result.loaded.sprints.sprints.map((s) => s.id)).toEqual(['Phase 0', 'Phase 1', 'Phase 2']);
    expect(result.loaded.sprints.sprintOf(result.loaded.tasks[0])).toBe('Phase 0');
    expect(result.loaded.projectName).toBe('Standard Project');
    expect(result.validators).toEqual({ etag: '"abc"', lastModified: 'Sat, 24 Oct 2026 10:00:00 GMT' });
  });

  it('asks whether it changed; a 304 means unchanged, without parsing', async () => {
    const fetchFn = vi.fn().mockResolvedValue(new Response(null, { status: 304 }));
    const since = { etag: '"abc"', lastModified: 'Sat, 24 Oct 2026 10:00:00 GMT' };
    expect(await loadTasks('abcd1234', fetchFn, since)).toEqual({ unchanged: true });
    expect(fetchFn).toHaveBeenCalledWith(v1Tasks('abcd1234'), {
      cache: 'no-store',
      headers: { 'If-None-Match': '"abc"', 'If-Modified-Since': 'Sat, 24 Oct 2026 10:00:00 GMT' },
    });
  });

  it('takes the task data’s size from the server, for the archive notice', async () => {
    const result = await loadTasks(
      'p1',
      vi.fn().mockResolvedValue(new Response(JSON.stringify(asTaskViews(standard, 4321)))),
    );
    expect(!result.unchanged && result.loaded.bytes).toBe(4321);
  });

  it('takes the vocabulary as atm resolved it (ATM-718); the defaults from a server that sends none', async () => {
    const vocabulary = {
      statuses: [
        { id: 'open', label: 'Open', kind: 'todo' },
        { id: 'shipped', label: 'Shipped', kind: 'done' },
      ],
      types: [{ id: 'chore', label: 'Chore' }],
      priorities: [{ id: 'must', label: 'Must' }],
      default_priority: 'must',
      labels: [],
      components: [{ id: 'api', label: 'API', paths: [] }],
      workflow: { type: 'direct' },
      review: 'none',
    };
    const served = await loadTasks(
      'p1',
      vi.fn().mockResolvedValue(new Response(JSON.stringify({ ...asTaskViews(standard), vocabulary }))),
    );
    const vocab = !served.unchanged ? served.loaded.vocab : null;
    expect(vocab?.statuses.map((s) => s.id)).toEqual(['open', 'shipped']);
    expect([vocab?.defaultPriority, vocab?.components[0].label, vocab?.workflow?.type]).toEqual([
      'must',
      'API',
      'direct',
    ]);
    const none = await loadTasks('p1', vi.fn().mockResolvedValue(new Response(JSON.stringify(asTaskViews(standard)))));
    expect(!none.unchanged && none.loaded.vocab).toBe(DEFAULT_VOCABULARY);
  });

  it('takes whether the project keeps an archive (ATM-1216): kept unless atm says not', async () => {
    const answer = (archive: unknown) =>
      loadTasks(
        'p1',
        vi.fn(async () => new Response(JSON.stringify({ ...asTaskViews(standard), archive }))),
      ).then((r) => !r.unchanged && r.loaded.archive);
    expect(await answer('not_needed')).toBe('not_needed');
    expect(await answer('kept')).toBe('kept');
    expect(await answer(undefined)).toBe('kept');
    expect(await answer('maybe')).toBe('kept');
  });

  it('a 304 without having asked is an error', async () => {
    const fetchFn = vi.fn().mockResolvedValue(new Response(null, { status: 304 }));
    await expect(loadTasks('p1', fetchFn)).rejects.toThrow('HTTP 304');
  });

  it('rejects with the HTTP status', async () => {
    const fetchFn = vi.fn().mockResolvedValue(jsonResponse('not found', 404));
    await expect(loadTasks('p1', fetchFn)).rejects.toThrow('HTTP 404');
  });

  it('rejects on invalid JSON', async () => {
    const fetchFn = vi.fn().mockResolvedValue(jsonResponse('{ not json'));
    await expect(loadTasks('p1', fetchFn)).rejects.toThrow(SyntaxError);
  });
});

describe('loadProject (ATM-1218)', () => {
  it('asks the tasks route for none of its tasks, its collection named; takes what comes with them', async () => {
    const answer = { ...asTaskViews(standard, 99), tasks: [], archive: 'not_needed', archive_hint: null };
    const fetchFn = vi.fn(async () => new Response(JSON.stringify(answer), { headers: { ETag: '"p1"' } }));
    const result = await loadProject('p1', fetchFn);
    expect(fetchFn).toHaveBeenCalledWith(`${v1Tasks('p1')}?limit=0`, { cache: 'no-store', headers: {} });
    expect(result.unchanged).toBe(false);
    if (result.unchanged) return;
    expect([result.loaded.projectName, result.loaded.bytes, result.loaded.archive]).toEqual([
      'Standard Project',
      99,
      'not_needed',
    ]);
    expect(result.loaded.sprints.sprints.map((s) => s.id)).toEqual(['Phase 0', 'Phase 1', 'Phase 2']);
    expect('tasks' in result.loaded).toBe(false);
    expect(result.validators).toEqual({ etag: '"p1"' });
    await loadProject('p1', fetchFn, undefined, 'inbox');
    expect(fetchFn).toHaveBeenLastCalledWith(`${v1Tasks('p1')}?collection=inbox&limit=0`, {
      cache: 'no-store',
      headers: {},
    });
  });

  it('asks whether it changed; a 304 means unchanged', async () => {
    const fetchFn = vi.fn().mockResolvedValue(new Response(null, { status: 304 }));
    expect(await loadProject('p1', fetchFn, { etag: '"p1"' })).toEqual({ unchanged: true });
  });
});

describe('loadArchive', () => {
  it("fetches the project's archived tasks from the v1 route (T-372), conditionally once it has validators", async () => {
    const response = new Response(JSON.stringify(asTaskViews(archive)), { headers: { ETag: '"a1"' } });
    const fetchFn = vi.fn().mockResolvedValue(response);
    const result = await loadArchive('p1', fetchFn);
    expect(fetchFn).toHaveBeenCalledWith(`${v1Tasks('p1')}?archived=true`, { cache: 'no-store', headers: {} });
    expect(!result.unchanged && result.tasks.map((t) => t.id)).toEqual(['T-090', 'T-091', 'T-092']);
    expect(!result.unchanged && result.validators).toEqual({ etag: '"a1"' });
    const again = vi.fn().mockResolvedValue(new Response(null, { status: 304 }));
    expect(await loadArchive('p1', again, { etag: '"a1"' })).toEqual({ unchanged: true });
  });

  it('a missing archive (404) is an empty one; a malformed one has no tasks; a server error rejects', async () => {
    const missing = await loadArchive('p1', vi.fn().mockResolvedValue(jsonResponse('not found', 404)));
    expect(missing).toEqual({ unchanged: false, tasks: [], validators: {} });
    const odd = await loadArchive('p1', vi.fn().mockResolvedValue(jsonResponse({ tasks: 'x' })));
    expect(!odd.unchanged && odd.tasks).toEqual([]);
    await expect(loadArchive('p1', vi.fn().mockResolvedValue(jsonResponse('boom', 500)))).rejects.toThrow('HTTP 500');
  });
});

describe('loadKanban (ATM-1352)', () => {
  const kinds = { todo: 1, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 };
  const claim = {
    task: 'T-090',
    agent: 'claude:a',
    claimed_at: '2026-12-26T08:00:00Z',
    lease_expires_at: '2026-12-26T10:00:00Z',
  };
  const answer = {
    cursor: 'c1',
    heading: {
      facts: { ...asTaskViews(standard, 99), tasks: [] },
      sprints: { sprints: [], backlog: 4 },
      releases: { releases: [{ id: '2.0' }] },
      claims: { claims: [claim] },
      sync: { sync: null },
      tally: { working: { tasks: 7 } },
      facets: { working: { tasks: 7, facets: { matching: 1 } } },
      stats: { total: 7 },
    },
    columns: [{ statuses: ['todo'], ...asTaskViews(archive), total: 30, kinds }],
  };

  it('asks the kanban route with the query, never cached, and answers what the separate loads gave and each column’s page', async () => {
    const fetchFn = vi.fn(async () => jsonResponse(answer));
    const loaded = await loadKanban('p1', new URLSearchParams('sprint=:active'), fetchFn);
    expect(fetchFn).toHaveBeenCalledWith('/api/v1/projects/p1/kanban?sprint=%3Aactive', { cache: 'no-store' });
    expect([loaded.loaded.projectName, loaded.loaded.sprints.backlog, loaded.loaded.releases]).toEqual([
      'Standard Project',
      4,
      [{ id: '2.0' }],
    ]);
    expect([...loaded.claims.keys()]).toEqual(['T-090']);
    expect([loaded.tally, loaded.facets, loaded.stats, loaded.sync]).toEqual([
      answer.heading.tally,
      answer.heading.facets,
      { total: 7 },
      null,
    ]);
    expect(loaded.columns[0].statuses).toEqual(['todo']);
    expect(loaded.columns[0].page.tasks.map((t) => t.id)).toEqual(['T-090', 'T-091', 'T-092']);
    expect([loaded.columns[0].page.total, loaded.columns[0].page.kinds]).toEqual([30, kinds]);
  });

  it('a refusal or a route this atm doesn’t have rejects, so the page asks the parts apart', async () => {
    await expect(
      loadKanban(
        'p1',
        new URLSearchParams(),
        vi.fn(async () => jsonResponse({ error: 'not found' }, 404)),
      ),
    ).rejects.toThrow('not found');
  });

  it('the Graph and Progress tabs ask their routes with the query and answer the same heading with their own part', async () => {
    const graph = { working: [], archived: [] };
    const history = { working: [], archived: [{ id: 'T-1' }] };
    const fetchFn = vi.fn(async (url: RequestInfo | URL) =>
      jsonResponse(
        String(url).includes('graph-page') ? { heading: answer.heading, graph } : { heading: answer.heading, history },
      ),
    );
    const onGraph = await loadGraphPage('p1', new URLSearchParams('sprint=S1'), fetchFn);
    expect(fetchFn).toHaveBeenLastCalledWith('/api/v1/projects/p1/graph-page?sprint=S1', { cache: 'no-store' });
    expect([onGraph.loaded.projectName, onGraph.stats, onGraph.graph]).toEqual([
      'Standard Project',
      { total: 7 },
      graph,
    ]);
    const onProgress = await loadProgressPage('p1', new URLSearchParams(), fetchFn);
    expect(fetchFn).toHaveBeenLastCalledWith('/api/v1/projects/p1/progress-page', { cache: 'no-store' });
    expect([[...onProgress.claims.keys()], onProgress.history]).toEqual([['T-090'], history]);
    const refused = vi.fn(async () => jsonResponse({ error: 'not found' }, 404));
    await expect(loadGraphPage('p1', new URLSearchParams(), refused)).rejects.toThrow('not found');
    await expect(loadProgressPage('p1', new URLSearchParams(), refused)).rejects.toThrow('not found');
  });

  describe('a refresh since the tab’s page (ATM-1354)', () => {
    const doneKinds = { ...kinds, todo: 0, done: 1 };
    const twoColumns = {
      ...answer,
      columns: [
        { statuses: ['todo'], ...asTaskViews(archive), total: 3, kinds },
        { statuses: ['done'], tasks: [], total: 0, kinds: doneKinds },
      ],
    };
    const headingChanges = (more: Record<string, unknown> = {}) => ({
      claims: { claims: [] },
      sync: { sync: null },
      tally: null,
      facets: null,
      stats: null,
      sprints: null,
      releases: null,
      changed: [],
      ...more,
    });
    const first = () =>
      loadKanban(
        'p1',
        new URLSearchParams('sprint=S1'),
        vi.fn(async () => jsonResponse(twoColumns)),
      );

    it('asks with the page’s cursor; a column answered again takes its page, another keeps its cards but the changed task', async () => {
      const last = await first();
      const done = asTaskViews(archive).tasks[1];
      const changes = {
        answer: 'changes',
        cursor: 'c2',
        heading: headingChanges({ tally: { working: { tasks: 8 } }, changed: ['T-091'] }),
        columns: [
          { statuses: ['todo'], tasks: null, total: 2, kinds },
          { statuses: ['done'], tasks: [done], total: 1, kinds: doneKinds },
        ],
      };
      const fetchFn = vi.fn(async () => jsonResponse(changes));
      const loaded = await loadKanban('p1', new URLSearchParams('sprint=S1'), fetchFn, last);
      expect(fetchFn).toHaveBeenCalledWith('/api/v1/projects/p1/kanban?sprint=S1&since=c1', { cache: 'no-store' });
      expect(loaded.cursor).toBe('c2');
      expect(loaded.columns.map((c) => [c.statuses[0], c.page.tasks.map((t) => t.id), c.page.total])).toEqual([
        ['todo', ['T-090', 'T-092'], 2],
        ['done', ['T-091'], 1],
      ]);
      expect([loaded.tally, loaded.facets, loaded.stats]).toEqual([{ working: { tasks: 8 } }, last.facets, last.stats]);
      expect([...loaded.claims.keys()]).toEqual([]);
      expect(loaded.loaded).toBe(last.loaded);
    });

    it('nothing changed: the columns and the counts as they were, the claims as answered', async () => {
      const last = await first();
      const unchanged = { answer: 'changes', cursor: 'c1', heading: headingChanges(), columns: [] };
      const loaded = await loadKanban(
        'p1',
        new URLSearchParams('sprint=S1'),
        vi.fn(async () => jsonResponse(unchanged)),
        last,
      );
      expect(loaded.columns).toBe(last.columns);
      expect([loaded.tally, loaded.loaded]).toEqual([last.tally, last.loaded]);
    });

    it('a sprint changed: the sprints and releases as answered', async () => {
      const last = await first();
      const changes = {
        answer: 'changes',
        cursor: 'c3',
        heading: headingChanges({ sprints: { sprints: [], backlog: 9 }, releases: { releases: [] } }),
        columns: [],
      };
      const loaded = await loadKanban(
        'p1',
        new URLSearchParams('sprint=S1'),
        vi.fn(async () => jsonResponse(changes)),
        last,
      );
      expect([loaded.loaded.sprints.backlog, loaded.loaded.releases, loaded.loaded.projectName]).toEqual([
        9,
        [],
        'Standard Project',
      ]);
    });

    it('the whole page, when atm answers it, is the page', async () => {
      const last = await first();
      const page = { ...answer, answer: 'page', cursor: 'c9' };
      const loaded = await loadKanban(
        'p1',
        new URLSearchParams('sprint=S1'),
        vi.fn(async () => jsonResponse(page)),
        last,
      );
      expect([loaded.cursor, loaded.columns.length, loaded.columns[0].page.total]).toEqual(['c9', 1, 30]);
    });

    it('the Graph and Progress tabs put each changed node in its place, a new one last, and drop the others changed', async () => {
      const node = (id: string, name = id) => ({ id, name });
      const graphPage = {
        cursor: 'g1',
        heading: answer.heading,
        graph: { working: [node('T-1'), node('T-2'), node('T-3')], archived: [node('T-0')] },
      };
      const last = await loadGraphPage(
        'p1',
        new URLSearchParams(),
        vi.fn(async () => jsonResponse(graphPage)),
      );
      const changes = {
        answer: 'changes',
        cursor: 'g2',
        heading: headingChanges({ changed: ['T-2', 'T-3', 'T-4', 'T-0'] }),
        working: [node('T-2', 'renamed'), node('T-4')],
        archived: [node('T-3')],
        removed: ['T-0'],
      };
      const fetchFn = vi.fn(async () => jsonResponse(changes));
      const loaded = await loadGraphPage('p1', new URLSearchParams(), fetchFn, last);
      expect(fetchFn).toHaveBeenCalledWith('/api/v1/projects/p1/graph-page?since=g1', { cache: 'no-store' });
      expect(loaded.graph).toEqual({
        working: [node('T-1'), node('T-2', 'renamed'), node('T-4')],
        archived: [node('T-3')],
      });
      const progressPage = { cursor: 'h1', heading: answer.heading, history: { working: [node('T-1')], archived: [] } };
      const before = await loadProgressPage(
        'p1',
        new URLSearchParams(),
        vi.fn(async () => jsonResponse(progressPage)),
      );
      const history = {
        ...changes,
        cursor: 'h2',
        heading: headingChanges({ changed: ['T-1'] }),
        working: [],
        archived: [],
        removed: ['T-1'],
      };
      const after = await loadProgressPage(
        'p1',
        new URLSearchParams(),
        vi.fn(async () => jsonResponse(history)),
        before,
      );
      expect([after.cursor, after.history]).toEqual(['h2', { working: [], archived: [] }]);
    });
  });
});

describe('loadListGroups', () => {
  const kinds = { todo: 1, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 };

  it('asks the list route with the query, the grouping and the groups, never cached, and answers each group’s page by its key', async () => {
    const answer = { heading: {}, groups: [{ key: 'S1', ...asTaskViews(archive), total: 30, kinds }] };
    const fetchFn = vi.fn(async () => jsonResponse(answer));
    const groups = await loadListGroups(
      'p1',
      new URLSearchParams('status=todo'),
      'sprint',
      ['S1', ':backlog'],
      fetchFn,
    );
    expect(fetchFn).toHaveBeenCalledWith('/api/v1/projects/p1/list?status=todo&by=sprint&group=S1&group=%3Abacklog', {
      cache: 'no-store',
    });
    expect([...groups.keys()]).toEqual(['S1']);
    expect(groups.get('S1')!.tasks.map((t) => t.id)).toEqual(['T-090', 'T-091', 'T-092']);
    expect([groups.get('S1')!.total, groups.get('S1')!.kinds]).toEqual([30, kinds]);
  });

  it('a refusal or a route this atm doesn’t have rejects, so the groups ask apart', async () => {
    await expect(
      loadListGroups(
        'p1',
        new URLSearchParams(),
        'sprint',
        [],
        vi.fn(async () => jsonResponse({ error: 'not found' }, 404)),
      ),
    ).rejects.toThrow('not found');
  });
});

describe('loadTaskPage (ATM-1235)', () => {
  it('asks the tasks route with the query, never cached, and answers its tasks, total and kinds', async () => {
    const kinds = { todo: 2, active: 0, review: 0, blocked: 0, done: 1, skipped: 0 };
    const views = { ...asTaskViews(archive), total: 40, kinds };
    const fetchFn = vi.fn(async () => jsonResponse(views));
    const page = await loadTaskPage('p1', 'label=ui&offset=0&limit=3', fetchFn);
    expect(fetchFn).toHaveBeenCalledWith(`${v1Tasks('p1')}?label=ui&offset=0&limit=3`, { cache: 'no-store' });
    expect(page.tasks.map((t) => t.id)).toEqual(['T-090', 'T-091', 'T-092']);
    expect([page.total, page.kinds]).toEqual([40, kinds]);
    const bare = await loadTaskPage(
      'p1',
      'offset=0',
      vi.fn(async () => jsonResponse({ tasks: [] })),
    );
    expect([bare.total, bare.kinds.todo]).toEqual([0, 0]);
  });

  it('no archive is an empty one; a refusal or anything else that fails rejects', async () => {
    const missing = vi.fn().mockResolvedValue(jsonResponse({ error: 'no archive' }, 404));
    expect(await loadTaskPage('p1', 'offset=0&archived=true', missing)).toEqual({
      tasks: [],
      total: 0,
      kinds: { todo: 0, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 },
    });
    await expect(loadTaskPage('p1', 'offset=0', missing)).rejects.toThrow('HTTP 404');
    const refused = vi.fn().mockResolvedValue(jsonResponse({ error: 'no sprint X' }, 400));
    await expect(loadTaskPage('p1', 'sprint=X', refused)).rejects.toThrow('HTTP 400');
  });
});

describe('findTasks', () => {
  it('asks the tasks route with the search, the collection and the archive, and answers the IDs it lists', async () => {
    const fetchFn = vi.fn(async () => jsonResponse(asTaskViews(archive)));
    const result = await findTasks('p1', 'config*', {}, fetchFn);
    expect(fetchFn).toHaveBeenCalledWith(`${v1Tasks('p1')}?search=config*`, { cache: 'no-store' });
    expect(result).toEqual({ ids: new Set(['T-090', 'T-091', 'T-092']) });
    await findTasks('p1', 'a "b"', { collection: 'inbox', archived: true }, fetchFn);
    expect(fetchFn).toHaveBeenLastCalledWith(`${v1Tasks('p1')}?search=a+%22b%22&collection=inbox&archived=true`, {
      cache: 'no-store',
    });
    await findTasks('p1', 'x', { limit: 0 }, fetchFn);
    expect(fetchFn).toHaveBeenLastCalledWith(`${v1Tasks('p1')}?search=x&limit=0`, { cache: 'no-store' });
  });

  it('a text atm refuses is its words; no archive finds nothing; anything else that fails rejects', async () => {
    const refused = vi.fn().mockResolvedValue(jsonResponse({ error: 'search "name:x" has \':\'' }, 400));
    expect(await findTasks('p1', 'name:x', {}, refused)).toEqual({ refused: 'search "name:x" has \':\'' });
    const missing = vi.fn().mockResolvedValue(jsonResponse({ error: 'no archive' }, 404));
    expect(await findTasks('p1', 'x', { archived: true }, missing)).toEqual({ ids: new Set() });
    await expect(findTasks('p1', 'x', {}, missing)).rejects.toThrow('HTTP 404');
    await expect(findTasks('p1', 'x', {}, vi.fn().mockResolvedValue(jsonResponse('boom', 500)))).rejects.toThrow(
      'HTTP 500',
    );
    await expect(findTasks('p1', 'x', {}, vi.fn().mockRejectedValue(new Error('offline')))).rejects.toThrow('offline');
  });
});
