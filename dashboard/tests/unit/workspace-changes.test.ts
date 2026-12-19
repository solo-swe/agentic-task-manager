import { beforeEach, describe, expect, it, vi } from 'vitest';

// The workspaces' changes (lib/api/workspace-changes.ts, ATM-844): in the app its commands, a fake recording what it
// was asked; in the browser the server's routes, fetch stubbed, with the page's session token (review-changes'
// `token`, faked)
const app = vi.hoisted(() => ({
  inApp: true,
  invoke: vi.fn(),
  token: 'tok' as string | null,
  browserFetch: vi.fn(),
}));
// The client's own request, URLs and change results stay real (ATM-745): what reaches the fetch given is what is
// checked
vi.mock('../../src/lib/api/http', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../src/lib/api/http')>()),
  get inApp() {
    return app.inApp;
  },
  get browserFetch() {
    return app.browserFetch;
  },
}));
vi.mock('../../src/lib/api/review-changes', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../src/lib/api/review-changes')>()),
  token: async () => app.token,
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: app.invoke, isTauri: () => false }));

const {
  addFolder,
  addKnownProject,
  chooseFolder,
  createWorkspace,
  deleteWorkspace,
  editWorkspace,
  loadMembers,
  loadRemoteMembers,
  moveProject,
  moveRemoteProject,
  pruneWorkspace,
  removeProject,
  removeRemoteEntry,
  setUpFolder,
} = await import('../../src/lib/api/workspace-changes');

describe('the workspaces’ changes', () => {
  beforeEach(() => {
    app.inApp = true;
    app.token = 'tok';
    app.invoke.mockReset();
    vi.unstubAllGlobals();
  });

  const sendAll = async () => [
    await createWorkspace('my w', { name: 'Mine', icon: 'star' }),
    await editWorkspace('my w', { color: 'blue', order: { before: null } }),
    await deleteWorkspace('my w'),
    await addKnownProject('my w', 'default', 'p 1'),
    await removeProject('my w', 'p 1'),
    await moveProject('my w', 'p 1', 'p 2'),
    await moveProject('my w', 'p 2', null),
  ];

  it('in the app, each is its command with its arguments, the answer its body', async () => {
    app.invoke.mockResolvedValue({ done: 1 });
    expect(await sendAll()).toEqual(Array(7).fill({ ok: true, body: { done: 1 } }));
    expect(await pruneWorkspace('my w')).toEqual({ ok: true, body: { done: 1 } });
    expect(app.invoke.mock.calls).toEqual([
      ['create_workspace', { workspace: 'my w', look: { name: 'Mine', icon: 'star' } }],
      ['edit_workspace', { workspace: 'my w', edit: { color: 'blue', order: { before: null } } }],
      ['delete_workspace', { workspace: 'my w' }],
      ['add_workspace_project', { workspace: 'my w', from: { kind: 'known', workspace: 'default', project: 'p 1' } }],
      ['remove_workspace_project', { workspace: 'my w', project: 'p 1' }],
      ['move_workspace_project', { workspace: 'my w', project: 'p 1', before: 'p 2' }],
      ['move_workspace_project', { workspace: 'my w', project: 'p 2', before: null }],
      ['prune_workspace', { workspace: 'my w' }],
    ]);
  });

  it('in the app, a refusal is its message, or what was thrown', async () => {
    app.invoke.mockRejectedValueOnce({ message: 'no such workspace' });
    expect(await deleteWorkspace('w')).toEqual({ ok: false, message: 'no such workspace' });
    app.invoke.mockRejectedValueOnce('broken');
    expect(await deleteWorkspace('w')).toEqual({ ok: false, message: 'broken' });
  });

  it('in the browser, each is its route under api/v2/workspaces, with the token, as JSON', async () => {
    app.inApp = false;
    const fetch = vi.fn(async () => new Response('{"done":1}', { status: 200 }));
    vi.stubGlobal('fetch', fetch);
    expect(await sendAll()).toEqual(Array(7).fill({ ok: true, body: { done: 1 } }));
    const base = '/api/v2/workspaces';
    expect(fetch.mock.calls.map(([url, init]: unknown[]) => [url, init])).toEqual(
      [
        [base, 'POST', { id: 'my w', name: 'Mine', icon: 'star' }],
        [`${base}/my%20w`, 'PATCH', { color: 'blue', order: { before: null } }],
        [`${base}/my%20w`, 'DELETE', {}],
        [`${base}/my%20w/projects`, 'POST', { workspace: 'default', project: 'p 1' }],
        [`${base}/my%20w/projects/p%201`, 'DELETE', {}],
        [`${base}/my%20w/projects/p%201`, 'PATCH', { before: 'p 2' }],
        [`${base}/my%20w/projects/p%202`, 'PATCH', { before: null }],
      ].map(([url, method, body]) => [
        url,
        {
          method,
          headers: { 'Content-Type': 'application/json', 'X-Atm-Session': 'tok' },
          body: JSON.stringify(body),
          cache: 'no-store',
        },
      ]),
    );
  });

  it('in the browser, a refusal is the server’s error or its status; a failed request its message', async () => {
    app.inApp = false;
    vi.stubGlobal('fetch', async () => new Response('{"error":"taken"}', { status: 409 }));
    expect(await createWorkspace('w', {})).toEqual({ ok: false, message: 'taken' });
    vi.stubGlobal('fetch', async () => new Response('not json', { status: 500 }));
    expect(await createWorkspace('w', {})).toEqual({ ok: false, message: 'HTTP 500' });
    vi.stubGlobal('fetch', async () => new Response('not json', { status: 200 }));
    expect(await createWorkspace('w', {})).toEqual({ ok: true, body: {} });
    vi.stubGlobal('fetch', async () => {
      throw new Error('offline');
    });
    expect(await createWorkspace('w', {})).toEqual({ ok: false, message: 'offline' });
  });

  it('in the browser without the page’s token, nothing is sent; pruning is the app’s', async () => {
    app.inApp = false;
    app.token = null;
    const fetch = vi.fn();
    vi.stubGlobal('fetch', fetch);
    expect(await deleteWorkspace('w')).toEqual({
      ok: false,
      message: 'This page wasn’t served by atm, so it can’t change the workspaces.',
    });
    expect((await pruneWorkspace('w')).ok).toBe(false);
    expect(fetch).not.toHaveBeenCalled();
  });

  it.each(['', '.', '..'])('an ID that is %j is refused, nothing sent', async (id) => {
    const results = [
      await createWorkspace(id, {}),
      await editWorkspace(id, {}),
      await deleteWorkspace(id),
      await addKnownProject('w', id, 'p'),
      await addKnownProject('w', 'default', id),
      await removeProject(id, 'p'),
      await removeProject('w', id),
      await moveProject(id, 'p', null),
      await moveProject('w', id, null),
      await moveProject('w', 'p', id),
      await pruneWorkspace(id),
    ];
    for (const result of results)
      expect(result).toEqual({ ok: false, message: 'A workspace or project ID can’t be empty, . or ..' });
    expect(app.invoke).not.toHaveBeenCalled();
  });
});

// ATM-1092: a remote project moves within its machine's group, by the app's own command
describe('a remote project moved', () => {
  const home = { machine: 'box', machineName: 'Build box', workspace: 'work', project: 'p 1' };
  beforeEach(() => {
    app.inApp = true;
    app.invoke.mockReset();
    vi.unstubAllGlobals();
  });

  it('in the app, its command with the machine, its workspace there and its ID there', async () => {
    app.invoke.mockResolvedValue({ moved: true });
    expect(await moveRemoteProject('my w', home, 'p 2')).toEqual({ ok: true, body: { moved: true } });
    expect(await moveRemoteProject('my w', home, null)).toEqual({ ok: true, body: { moved: true } });
    const args = { workspace: 'my w', machine: 'box', serverWorkspace: 'work', project: 'p 1' };
    expect(app.invoke.mock.calls).toEqual([
      ['move_remote_project', { ...args, before: 'p 2' }],
      ['move_remote_project', { ...args, before: null }],
    ]);
  });

  it('in the app, a refusal is its message', async () => {
    app.invoke.mockRejectedValueOnce({ message: 'no project p 1 of work on box here' });
    expect(await moveRemoteProject('w', home, null)).toEqual({
      ok: false,
      message: 'no project p 1 of work on box here',
    });
  });

  it('in the browser: the app’s, nothing sent', async () => {
    app.inApp = false;
    const fetch = vi.fn();
    vi.stubGlobal('fetch', fetch);
    expect(await moveRemoteProject('w', home, null)).toEqual({
      ok: false,
      message: 'Moving a remote project is the app’s.',
    });
    expect(fetch).not.toHaveBeenCalled();
  });

  it.each(['', '.', '..'])('an ID that is %j is refused, nothing sent', async (id) => {
    for (const result of [
      await moveRemoteProject(id, home, null),
      await moveRemoteProject('w', { ...home, project: id }, null),
      await moveRemoteProject('w', home, id),
    ])
      expect(result).toEqual({ ok: false, message: 'A workspace or project ID can’t be empty, . or ..' });
    expect(app.invoke).not.toHaveBeenCalled();
  });
});

// ATM-1107: a remote entry leaves a workspace, by the app's own command
describe('a remote entry removed', () => {
  const entry = { machine: 'box', workspace: 'work', project: 'p 1' };
  beforeEach(() => {
    app.inApp = true;
    app.invoke.mockReset();
    vi.unstubAllGlobals();
  });

  it('in the app, its command with the machine, its workspace there and its project there, or none for all', async () => {
    app.invoke.mockResolvedValue({ removed: true });
    expect(await removeRemoteEntry('my w', entry)).toEqual({ ok: true, body: { removed: true } });
    expect(await removeRemoteEntry('my w', { ...entry, project: null })).toEqual({ ok: true, body: { removed: true } });
    const args = { workspace: 'my w', machine: 'box', serverWorkspace: 'work' };
    expect(app.invoke.mock.calls).toEqual([
      ['remove_remote_project', { ...args, project: 'p 1' }],
      ['remove_remote_project', { ...args, project: null }],
    ]);
  });

  it('in the app, a refusal is its message', async () => {
    app.invoke.mockRejectedValueOnce({ message: 'no workspace w' });
    expect(await removeRemoteEntry('w', entry)).toEqual({ ok: false, message: 'no workspace w' });
  });

  it('in the browser: the app’s, nothing sent', async () => {
    app.inApp = false;
    const fetch = vi.fn();
    vi.stubGlobal('fetch', fetch);
    expect(await removeRemoteEntry('w', entry)).toEqual({
      ok: false,
      message: 'Removing a remote project is the app’s.',
    });
    expect(fetch).not.toHaveBeenCalled();
  });

  it.each(['', '.', '..'])('an ID that is %j is refused, nothing sent', async (id) => {
    for (const result of [
      await removeRemoteEntry(id, entry),
      await removeRemoteEntry('w', { ...entry, machine: id }),
      await removeRemoteEntry('w', { ...entry, workspace: id }),
      await removeRemoteEntry('w', { ...entry, project: id }),
    ])
      expect(result).toEqual({ ok: false, message: 'A workspace or project ID can’t be empty, . or ..' });
    expect(app.invoke).not.toHaveBeenCalled();
  });
});

describe('a workspace’s members', () => {
  it('as its file lists them, by the fetch given; what isn’t one left out, a name falling back to the ID', async () => {
    const fetch = vi.fn(
      async () =>
        new Response(
          JSON.stringify({
            members: [
              { id: 'a', name: 'A', path: '/a', missing: true },
              { id: 'b', name: '', path: 3 },
              { name: 'no id' },
              null,
            ],
          }),
        ),
    );
    expect(await loadMembers('my w', fetch as never)).toEqual([
      { id: 'a', name: 'A', path: '/a', missing: true },
      { id: 'b', name: 'b', path: '', missing: false },
    ]);
    expect(fetch).toHaveBeenCalledWith('/api/v2/workspaces/my%20w/members', { cache: 'no-store' });
  });

  it('none when they can’t be read: an error, no list, a failed request, a bad ID; the browser’s fetch by default', async () => {
    expect(await loadMembers('w', (async () => new Response('{}', { status: 404 })) as never)).toEqual([]);
    expect(await loadMembers('w', (async () => new Response('{"members":3}')) as never)).toEqual([]);
    expect(
      await loadMembers('w', (async () => {
        throw new Error('offline');
      }) as never),
    ).toEqual([]);
    const fetch = vi.fn();
    expect(await loadMembers('..', fetch as never)).toEqual([]);
    expect(fetch).not.toHaveBeenCalled();
    app.browserFetch.mockResolvedValue(new Response('{"members":[{"id":"x"}]}'));
    expect(await loadMembers('w')).toEqual([{ id: 'x', name: 'x', path: '', missing: false }]);
  });

  // ATM-1053
  it('reads a workspace’s remote projects from its members, each with its machine', async () => {
    const fetch = vi.fn(
      async () =>
        new Response(
          JSON.stringify({
            members: [],
            remote: [
              { machine: 'box', machine_name: 'Build box', workspace: 'default', all: true, id: null, name: null },
              { machine_name: 'no machine' },
            ],
          }),
        ),
    );
    expect(await loadRemoteMembers('my w', fetch as never)).toEqual([
      { machine: 'box', machineName: 'Build box', workspace: 'default', all: true, id: null, name: null },
    ]);
    expect(fetch).toHaveBeenCalledWith('/api/v2/workspaces/my%20w/members', { cache: 'no-store' });
  });

  it('no remote projects when they can’t be read: an error, an older atm’s answer, a failed request, a bad ID', async () => {
    expect(await loadRemoteMembers('w', (async () => new Response('{}', { status: 404 })) as never)).toEqual([]);
    expect(await loadRemoteMembers('w', (async () => new Response('{"members":[]}')) as never)).toEqual([]);
    expect(await loadRemoteMembers('w', (async () => new Response('null')) as never)).toEqual([]);
    expect(
      await loadRemoteMembers('w', (async () => {
        throw new Error('offline');
      }) as never),
    ).toEqual([]);
    const fetch = vi.fn();
    expect(await loadRemoteMembers('..', fetch as never)).toEqual([]);
    expect(fetch).not.toHaveBeenCalled();
    app.browserFetch.mockResolvedValue(new Response('{"remote":[{"machine":"box"}]}'));
    expect(await loadRemoteMembers('w')).toEqual([
      { machine: 'box', machineName: 'box', workspace: 'default', all: false, id: null, name: null },
    ]);
  });
});

describe('a folder added to a workspace', () => {
  beforeEach(() => {
    app.inApp = true;
    app.invoke.mockReset();
  });

  it.each([
    ['added', { result: 'added', project: 'site' }, { ok: true, setUp: false }],
    ['there already', { result: 'already', project: 'site' }, { ok: true, setUp: false }],
    ['no project yet', { result: 'no_project', folder: '/code/site' }, { ok: true, setUp: true, folder: '/code/site' }],
  ])('%s', async (_, answer, expected) => {
    app.invoke.mockResolvedValue(answer);
    expect(await addFolder('work', '/code/site')).toEqual(expected);
    expect(app.invoke).toHaveBeenCalledWith('add_workspace_project', {
      workspace: 'work',
      from: { kind: 'folder', path: '/code/site' },
    });
  });

  it('refused by the app: its message', async () => {
    app.invoke.mockRejectedValue({ kind: 'invalid', message: 'not a folder: /nope' });
    expect(await addFolder('work', '/nope')).toEqual({ ok: false, message: 'not a folder: /nope' });
  });

  it('set up after the user’s word, by its own command', async () => {
    app.invoke.mockResolvedValue({ result: 'added', set_up: true });
    expect(await setUpFolder('work', '/code/new')).toEqual({ ok: true, body: { result: 'added', set_up: true } });
    expect(app.invoke).toHaveBeenCalledWith('set_up_workspace_project', { workspace: 'work', path: '/code/new' });
  });

  it.each([
    ['in the browser', false, 'work'],
    ['for an ID that is . or ..', true, '..'],
  ])('neither is sent %s', async (_, inApp, id) => {
    app.inApp = inApp;
    expect((await addFolder(id, '/code/site')).ok).toBe(false);
    expect((await setUpFolder(id, '/code/site')).ok).toBe(false);
    expect(app.invoke).not.toHaveBeenCalled();
  });
});

describe('a folder chosen in the system’s dialog', () => {
  beforeEach(() => {
    app.inApp = true;
    app.invoke.mockReset();
  });

  it.each([
    ['picked', '/code/site', { ok: true, path: '/code/site' }],
    ['canceled', null, { ok: true, path: null }],
  ])('%s', async (_, answer, expected) => {
    app.invoke.mockResolvedValue(answer);
    expect(await chooseFolder()).toEqual(expected);
    expect(app.invoke).toHaveBeenCalledWith('choose_folder');
  });

  it('the app failing: its message', async () => {
    app.invoke.mockRejectedValue({ kind: 'failed', message: 'not a path on disk' });
    expect(await chooseFolder()).toEqual({ ok: false, message: 'not a path on disk' });
  });

  it('in the browser: none, and nothing asked', async () => {
    app.inApp = false;
    expect(await chooseFolder()).toEqual({ ok: false, message: 'A folder is added in the atm app.' });
    expect(app.invoke).not.toHaveBeenCalled();
  });
});
