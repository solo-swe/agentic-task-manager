import { beforeEach, describe, expect, it, vi } from 'vitest';

// ATM-1039: a remote project's routes sent to its machine through the app's remote_request, its answers faked
const app = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: app.invoke, isTauri: () => false }));

const {
  askMachine,
  listRemoteProjects,
  offlineWrite,
  onWriteLost,
  remoteFetch,
  remoteHome,
  remotePageId,
  remoteRoute,
  setMachineApi,
  setMachineConnected,
  setRemoteHomes,
  writeMayBeLost,
} = await import('../../src/lib/api/remote');
const { API_VERSION } = await import('$generated/api');
const { machineChangesHeld } = await import('../../src/lib/api-version');
const { v1DocumentUrl } = await import('../../src/lib/api/http');
const { referenceTo } = await import('../../src/lib/documents');

const home = { machine: 'box', machineName: 'Build box', workspace: 'work', project: 'atm' };
const answer = (status: number, body = '', headers: [string, string][] = []) => ({
  status,
  headers,
  body: Array.from(new TextEncoder().encode(body)),
});
const lost = vi.fn();

beforeEach(() => {
  app.invoke.mockReset();
  lost.mockReset();
  onWriteLost(lost);
  setRemoteHomes([[remotePageId('atm', 'box'), home]]);
  setMachineConnected('box', true);
  setMachineApi('box', API_VERSION);
});

describe('the remote projects the page lists', () => {
  it('are named by their ID there and their machine’s, and found by it; a new list forgets the ones before', () => {
    expect(remotePageId('atm', 'box')).toBe('atm@box');
    expect(remoteHome('atm@box')).toEqual(home);
    expect(remoteHome('atm')).toBeUndefined();
    setRemoteHomes([]);
    expect(remoteHome('atm@box')).toBeUndefined();
  });
});

describe('a page URL’s route on its machine', () => {
  it.each([
    ['/api/v1/projects/atm%40box/tasks', 'api/v2/workspaces/work/projects/atm/tasks'],
    ['/api/v1/projects/atm@box/tasks?view=board', 'api/v2/workspaces/work/projects/atm/tasks?view=board'],
    // A board column's page and the tally with its filters (ATM-1241), as a local project asks them
    [
      '/api/v1/projects/atm@box/tasks?status=todo&sort=ready_first&offset=50&limit=50',
      'api/v2/workspaces/work/projects/atm/tasks?status=todo&sort=ready_first&offset=50&limit=50',
    ],
    [
      '/api/v1/projects/atm@box/tally?label=ui&backlog=true',
      'api/v2/workspaces/work/projects/atm/tally?label=ui&backlog=true',
    ],
    ['/api/v2/workspaces/default/projects/atm@box/reviews/CR-1', 'api/v2/workspaces/work/projects/atm/reviews/CR-1'],
    ['/api/v1/projects/atm@box/documents/docs/a%20b.md', 'api/v2/workspaces/work/projects/atm/documents/docs/a%20b.md'],
    ['/p/atm@box/claims.json', 'api/v2/workspaces/work/projects/atm/claims'],
    ['/p/atm@box/worktrees.json', 'api/v2/workspaces/work/projects/atm/worktrees'],
    ['/p/atm@box/logo', 'api/v2/workspaces/work/projects/atm/logo'],
    ['http://127.0.0.1:1234/api/v1/projects/atm@box/tasks', 'api/v2/workspaces/work/projects/atm/tasks'],
  ])('%s goes to %s', (url, path) => {
    expect(remoteRoute(url)).toEqual({ home, path });
  });

  it.each([
    ['a local project’s', '/api/v1/projects/atm/tasks'],
    ['the projects’ list', '/api/projects'],
    ['a project’s own address, no route', '/api/v1/projects/atm@box'],
    ['an empty route', '/api/v1/projects/atm@box/'],
    ['another file of p/', '/p/atm@box/tasks.json'],
    ['a page’s address', '/projects/atm@box/kanban'],
  ])('%s is no remote route', (_, url) => {
    expect(remoteRoute(url)).toBeNull();
  });

  // ATM-1045 (I40): a link in a remote project's document opens a document of that project, read from its machine;
  // one that leaves the project, or names a scheme or a host, is no document, and reaches no machine and no file here
  it('a link in a remote document stays in its project, on its machine', () => {
    const from = 'docs/guide/setup.md';
    const linked = referenceTo('../plan.md#L4', from);
    expect(linked).toEqual({ path: 'docs/plan.md', lines: [4, 4] });
    expect(remoteRoute(v1DocumentUrl('atm@box', linked!.path))).toEqual({
      home,
      path: 'api/v2/workspaces/work/projects/atm/documents?path=docs%2Fplan.md',
    });
    for (const href of [
      '../../../etc/passwd',
      'file:///etc/passwd',
      '//other.host/x.md',
      'C:\\Users\\me\\x.md',
      '..%2F..%2F..%2Fx.md',
    ]) {
      expect(referenceTo(href, from), href).toBeNull();
    }
  });
});

describe('a remote request', () => {
  const route = { home, path: 'api/v2/workspaces/work/projects/atm/tasks' };

  it('goes to its machine as the page made it, and its answer comes back as fetch’s', async () => {
    app.invoke.mockResolvedValueOnce(answer(200, '{"tasks":[]}', [['ETag', '"t1"']]));
    const res = await remoteFetch(route, {
      method: 'post',
      headers: { 'If-None-Match': '"t0"' },
      body: '{"a":1}',
    });
    expect(app.invoke).toHaveBeenCalledWith('remote_request', {
      machine: 'box',
      request: {
        method: 'POST',
        path: route.path,
        headers: [['if-none-match', '"t0"']],
        body: Array.from(new TextEncoder().encode('{"a":1}')),
      },
    });
    expect([res.status, res.headers.get('etag'), await res.json()]).toEqual([200, '"t1"', { tasks: [] }]);
  });

  it.each([204, 304])('a %s has no body', async (status) => {
    app.invoke.mockResolvedValueOnce(answer(status, 'ignored'));
    const res = await remoteFetch(route);
    expect([res.status, res.body]).toEqual([status, null]);
  });

  it('a GET with no body, bytes sent as they are', async () => {
    app.invoke.mockResolvedValueOnce(answer(200));
    await remoteFetch(route, { body: new Uint8Array([1, 2]) });
    expect(app.invoke.mock.calls[0][1].request).toMatchObject({ method: 'GET', body: [1, 2] });
  });

  it('a write while its machine isn’t connected is refused before it leaves; a read still goes', async () => {
    setMachineConnected('box', false);
    const res = await remoteFetch(route, { method: 'PATCH', body: '{}' });
    expect([res.status, await res.json()]).toEqual([503, { error: offlineWrite('Build box') }]);
    expect(app.invoke).not.toHaveBeenCalled();
    app.invoke.mockResolvedValueOnce(answer(200, '{}'));
    expect((await remoteFetch(route)).status).toBe(200);
  });

  it('a write while atm there speaks another change API is refused before it leaves; a read still goes (ATM-1196)', async () => {
    const [major, minor] = API_VERSION.split('.').map(Number);
    const cases: [string | null, string][] = [
      [`${major + 1}.0`, machineChangesHeld('Build box', 'server-newer')],
      [`${major - 1}.${minor}`, machineChangesHeld('Build box', 'server-older')],
      // An atm from before versions says none: older
      [null, machineChangesHeld('Build box', 'server-older')],
    ];
    for (const [api, words] of cases) {
      setMachineApi('box', api);
      const res = await remoteFetch(route, { method: 'POST', body: '{}' });
      expect([res.status, await res.json()], String(api)).toEqual([426, { error: words }]);
    }
    expect(app.invoke).not.toHaveBeenCalled();
    app.invoke.mockResolvedValueOnce(answer(200, '{}'));
    expect((await remoteFetch(route)).status).toBe(200);
    // Once it fits, writes go again
    setMachineApi('box', `${major}.${minor + 1}`);
    app.invoke.mockResolvedValueOnce(answer(200, '{}'));
    expect((await remoteFetch(route, { method: 'POST', body: '{}' })).status).toBe(200);
  });

  it('a write whose link dropped says it may not have been made, and the page reloads', async () => {
    app.invoke.mockRejectedValueOnce({ kind: 'failed', message: 'the connection dropped' });
    const res = await remoteFetch(route, { method: 'DELETE' });
    expect([res.status, await res.json()]).toEqual([503, { error: writeMayBeLost('Build box') }]);
    expect(lost).toHaveBeenCalledWith(home);
  });

  it.each([
    ['refused', 403],
    ['not_found', 404],
    ['invalid', 400],
    ['too_large', 413],
    ['conflict', 409],
  ])('an app error %s is its status, a write not lost', async (kind, status) => {
    app.invoke.mockRejectedValueOnce({ kind, message: 'why' });
    const res = await remoteFetch(route, { method: 'POST' });
    expect([res.status, await res.json()]).toEqual([status, { error: 'why' }]);
    expect(lost).not.toHaveBeenCalled();
  });

  it('a read that fails is a 503 with why; a bare failure says what it was', async () => {
    app.invoke.mockRejectedValueOnce({ kind: 'failed', message: 'offline' });
    const res = await remoteFetch(route);
    expect([res.status, await res.json()]).toEqual([503, { error: 'offline' }]);
    app.invoke.mockRejectedValueOnce('gone');
    expect(await (await remoteFetch(route)).json()).toEqual({ error: 'gone' });
    expect(lost).not.toHaveBeenCalled();
  });
});

// ATM-1041: a workspace's search and timeline there
describe('a GET asked of a machine', () => {
  it('its JSON answer, from the route given', async () => {
    app.invoke.mockResolvedValue(answer(200, '{"atm":["ATM-1"]}'));
    expect(await askMachine('box', 'api/v2/workspaces/work/search?q=x')).toEqual({ atm: ['ATM-1'] });
    expect(app.invoke).toHaveBeenCalledWith('remote_request', {
      machine: 'box',
      request: { method: 'GET', path: 'api/v2/workspaces/work/search?q=x', headers: [], body: [] },
    });
  });

  it('none when it can’t be asked, answers anything but 2xx, or not JSON', async () => {
    app.invoke.mockRejectedValueOnce({ kind: 'not_found', message: 'no machine box' });
    expect(await askMachine('box', 'x')).toBeNull();
    app.invoke.mockResolvedValueOnce(answer(404, '{"error":"no"}'));
    expect(await askMachine('box', 'x')).toBeNull();
    app.invoke.mockResolvedValueOnce(answer(200, 'not json'));
    expect(await askMachine('box', 'x')).toBeNull();
  });
});

describe('a machine’s workspace’s projects', () => {
  it('are asked with the tag last got, and come with theirs', async () => {
    app.invoke.mockResolvedValueOnce(answer(200, '{"projects":[{"id":"atm"}]}', [['etag', '"l2"']]));
    expect(await listRemoteProjects('box', 'work', '"l1"')).toEqual({
      ok: true,
      unchanged: false,
      projects: [{ id: 'atm' }],
      tag: '"l2"',
    });
    expect(app.invoke).toHaveBeenCalledWith('remote_request', {
      machine: 'box',
      request: {
        method: 'GET',
        path: 'api/v2/workspaces/work/projects',
        headers: [['If-None-Match', '"l1"']],
        body: [],
      },
    });
  });

  it('unchanged, say so; with no tag known, none is sent, none got is null', async () => {
    app.invoke.mockResolvedValueOnce(answer(304));
    expect(await listRemoteProjects('box', 'work', '"l1"')).toEqual({ ok: true, unchanged: true });
    app.invoke.mockResolvedValueOnce(answer(200, 'null'));
    expect(await listRemoteProjects('box', 'work')).toEqual({
      ok: true,
      unchanged: false,
      projects: undefined,
      tag: null,
    });
    expect(app.invoke.mock.calls[1][1].request.headers).toEqual([]);
  });

  it.each([
    ['an error status', () => app.invoke.mockResolvedValueOnce(answer(500)), 'HTTP 500'],
    ['a failure', () => app.invoke.mockRejectedValueOnce({ message: 'offline' }), 'offline'],
    ['a bare failure', () => app.invoke.mockRejectedValueOnce('gone'), 'gone'],
    ['malformed JSON', () => app.invoke.mockResolvedValueOnce(answer(200, '{')), expect.any(String)],
  ])('%s: not read, and why', async (_, given, message) => {
    given();
    expect(await listRemoteProjects('box', 'work')).toEqual({ ok: false, message });
  });
});
