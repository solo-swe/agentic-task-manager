import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';
import { fetchFile, type Fetch } from '../../src/lib/api/http';
import { answered, callFor, ipcFetch } from '../../src/lib/api/ipc';

describe('the IPC transport (T-457)', () => {
  afterEach(() => clearMocks());

  it('maps the v2 routes, and the v1 ones as the default workspace’s, to the app’s commands', () => {
    const at = (workspace: string) => ({ workspace, project: 'p1' });
    expect(callFor('/api/v2/workspaces')).toEqual({ command: 'list_workspaces', args: {} });
    expect(callFor('/api/v2/workspaces/my%20work/projects')).toEqual({
      command: 'list_projects',
      args: { workspace: 'my work' },
    });
    expect(callFor('/api/v2/workspaces/w/search?q=a+b')).toEqual({
      command: 'search',
      args: { workspace: 'w', q: 'a b' },
    });
    expect(callFor('/api/v2/workspaces/w/projects/p1/claims')).toEqual({ command: 'claims', args: at('w') });
    expect(callFor('/api/v2/workspaces/w/projects/p1/logo')).toEqual({ command: 'logo', args: at('w'), image: true });
    expect(callFor('/api/v2/workspaces/w/projects/p1/documents?path=docs/a.md')).toEqual({
      command: 'document',
      args: { ...at('w'), path: 'docs/a.md' },
    });
    expect(callFor('/api/projects')).toEqual({ command: 'list_projects', args: { workspace: 'default' } });
    expect(callFor('/api/search?q=x')).toEqual({ command: 'search', args: { workspace: 'default', q: 'x' } });
    expect(callFor('/p/p1/worktrees.json')).toEqual({ command: 'worktrees', args: at('default') });
    expect(callFor('/api/v1/projects/p1/files?path=x.png')).toEqual({
      command: 'file',
      args: { ...at('default'), path: 'x.png' },
      image: true,
    });
    const tasks = callFor('/api/v1/projects/p1/tasks?archived=true&status=todo&status=blocked&sprint=A%2C%20B')!;
    expect(tasks.command).toBe('project_tasks');
    expect(tasks.args.filters).toMatchObject({
      archived: true,
      status: ['todo', 'blocked'],
      sprint: ['A, B'],
      ready: false,
    });
    // The graph's own read (ATM-1224)
    expect(callFor('/api/v1/projects/p1/graph')).toEqual({ command: 'project_graph', args: at('default') });
    // The sprints' and releases' own reads (ATM-1256)
    expect(callFor('/api/v1/projects/p1/sprints')).toEqual({ command: 'project_sprints', args: at('default') });
    expect(callFor('/api/v2/workspaces/w/projects/p1/releases')).toEqual({
      command: 'project_releases',
      args: at('w'),
    });
    // The agents tab's own read (ATM-1231)
    expect(callFor('/api/v1/projects/p1/work')).toEqual({ command: 'project_work', args: at('default') });
    // The progress tab's and the activity chart's own read (ATM-1232)
    expect(callFor('/api/v1/projects/p1/history')).toEqual({ command: 'project_history', args: at('default') });
    // The clashes (ATM-1233)
    expect(callFor('/api/v1/projects/p1/clashes')).toEqual({ command: 'project_clashes', args: at('default') });
    // The tally takes the tasks route's filters, for its facets (ATM-1234)
    const tally = callFor('/api/v1/projects/p1/tally?collection=inbox&label=a&label=b')!;
    expect(tally.command).toBe('project_tally');
    expect(tally.args.filters).toMatchObject({ collection: 'inbox', label: ['a', 'b'], type: [] });
    // One task by its key (ATM-1222), the inbox's with its collection
    expect(callFor('/api/v2/workspaces/w/projects/p1/tasks/ATM-7')).toEqual({
      command: 'project_task',
      args: { ...at('w'), key: 'ATM-7', collection: null },
    });
    expect(callFor('/api/v1/projects/p1/tasks/IN%2015?collection=inbox')).toEqual({
      command: 'project_task',
      args: { ...at('default'), key: 'IN 15', collection: 'inbox' },
    });
    // One task's revisions and its undo list (ATM-1246), as many as `limit` asks
    expect(callFor('/api/v2/workspaces/w/projects/p1/tasks/ATM-7/changes')).toEqual({
      command: 'task_changes',
      args: { ...at('w'), key: 'ATM-7', collection: null, limit: null },
    });
    expect(callFor('/api/v1/projects/p1/tasks/ATM-7/changes?limit=20')).toEqual({
      command: 'task_changes',
      args: { ...at('default'), key: 'ATM-7', collection: null, limit: 20 },
    });
    // Nothing else: no whoami, no task file, nothing deeper than a route
    for (const url of [
      '/__atm/whoami',
      '/p/p1/tasks.json',
      '/api/v2/workspaces/w/projects/p1/tasks/x/comments',
      '/api/v2/workspaces/w/projects/p1/tasks/',
      '/api/v2',
      '/api/v1/projects/p1/milestones',
      '/api/v2/workspaces/w/settings',
      '/api/v2/workspaces/w/search/x',
      '/api/projects/p1',
    ])
      expect(callFor(url), url).toBeNull();
  });

  it('maps a project’s reviews, a review’s page and a file at a revision to their commands (ATM-574)', () => {
    const at = (workspace: string) => ({ workspace, project: 'p1' });
    const none = { q: '', status: [], author: undefined, reviewer: undefined, task: undefined, branch: undefined };
    for (const [url, workspace] of [
      ['/api/v2/workspaces/w/projects/p1/reviews', 'w'],
      ['/api/v1/projects/p1/reviews', 'default'],
    ] as const)
      expect(callFor(url), url).toEqual({ command: 'project_reviews', args: { ...at(workspace), filters: none } });
    expect(
      callFor(
        '/api/v1/projects/p1/reviews?q=two+words&status=open&status=live&status=&author=claude%3Aa&reviewer=Ana&task=ATM-1&branch=dev%2F1',
      ),
    ).toEqual({
      command: 'project_reviews',
      args: {
        ...at('default'),
        filters: {
          q: 'two words',
          status: ['open', 'live'],
          author: 'claude:a',
          reviewer: 'Ana',
          task: 'ATM-1',
          branch: 'dev/1',
        },
      },
    });
    expect(callFor('/api/v2/workspaces/w/projects/p1/reviews/CR-7?round=3&against=1')).toEqual({
      command: 'project_review',
      args: { ...at('w'), review: 'CR-7', round: 3, against: 1, base: undefined },
    });
    expect(callFor('/api/v1/projects/p1/reviews/CR%208.2')).toEqual({
      command: 'project_review',
      args: { ...at('default'), review: 'CR 8.2', round: undefined, against: undefined, base: undefined },
    });
    // An unsaved live view, against its base (ATM-628)
    expect(callFor('/api/v1/projects/p1/reviews/live?base=main')).toEqual({
      command: 'project_review',
      args: { ...at('default'), review: 'live', round: undefined, against: undefined, base: 'main' },
    });
    // A round that isn't a number goes to the command as it is, which refuses it as the route does
    expect(callFor('/api/v1/projects/p1/reviews/CR-7?round=x')!.args.round).toBeNaN();
    expect(callFor('/api/v1/projects/p1/documents?path=a.md&at=3fa1')).toEqual({
      command: 'document',
      args: { ...at('default'), path: 'a.md', at: '3fa1' },
    });
    expect(callFor('/api/v1/projects/p1/documents?path=a.md&at=')!.args.at).toBeUndefined();
    // No review named, deeper than a review, or under p/
    for (const url of [
      '/api/v1/projects/p1/reviews/',
      '/api/v1/projects/p1/reviews/CR-7/comments',
      '/api/v2/workspaces/w/projects/p1/reviews/CR-7/x',
      '/p/p1/reviews',
      '/p/p1/tasks',
      '/p/p1/documents?path=a.md',
      '/api/v1/projects/p1/tasks/',
    ])
      expect(callFor(url), url).toBeNull();
  });

  it('answers with the command’s JSON, an image’s bytes, or the error as its HTTP status', async () => {
    mockIPC((command, args) => {
      if (command === 'list_projects')
        return {
          tag: '"l1"',
          body: { projects: [{ id: 'p1', workspace: (args as { workspace: string }).workspace }] },
        };
      if (command === 'logo') return { content_type: 'image/png', data: [137, 80, 78, 71] };
      if (command === 'claims') throw { kind: 'not_found', message: 'unknown workspace' };
      return null;
    });
    const projects = await ipcFetch('/api/v2/workspaces/work/projects');
    expect(projects.status).toBe(200);
    expect(await projects.json()).toEqual({ projects: [{ id: 'p1', workspace: 'work' }] });
    const logo = await ipcFetch('/p/p1/logo');
    expect(logo.headers.get('Content-Type')).toBe('image/png');
    expect([...new Uint8Array(await logo.arrayBuffer())]).toEqual([137, 80, 78, 71]);
    const missing = await ipcFetch('/api/v2/workspaces/nope/projects/p1/claims');
    expect([missing.status, await missing.json()]).toEqual([404, { error: 'unknown workspace' }]);
    expect((await ipcFetch('/__atm/whoami')).status).toBe(404);
  });

  it('hands a command’s answer through as it is, never turned back into text (ATM-769)', async () => {
    const answer = { tasks: [{ task: { id: 'T-1' } }], bytes: 10 };
    mockIPC(() => ({ tag: '"t1"', body: answer }));
    const resp = await ipcFetch('/api/v1/projects/p1/tasks');
    expect([resp.ok, resp.status, resp.headers.get('Content-Type')]).toEqual([true, 200, 'application/json']);
    expect(await resp.json()).toBe(answer);
    expect(await resp.json()).toBe(answer);
    // Through the client's own reading, the same object
    const file = await fetchFile('/api/v1/projects/p1/tasks', ipcFetch as Fetch);
    expect(file.unchanged ? null : file.data).toBe(answer);
    // Text only when asked for it; a clone answers the same
    expect(await resp.text()).toBe(JSON.stringify(answer));
    expect(await resp.clone().json()).toBe(answer);
  });

  it('a JSON answer is ok only for a 2xx status', () => {
    for (const [status, ok] of [
      [200, true],
      [204, true],
      [299, true],
      [304, false],
      [404, false],
      [500, false],
    ] as const)
      expect([answered(null, status).ok, answered(null, status).status], String(status)).toEqual([ok, status]);
    expect(answered({}).status).toBe(200);
  });

  it('a command’s error comes through the client as its status', async () => {
    mockIPC(() => {
      throw { kind: 'not_found', message: 'no such project' };
    });
    await expect(fetchFile('/api/v1/projects/p1/tasks', ipcFetch as Fetch)).rejects.toThrow('HTTP 404');
    expect(await fetchFile('/api/v1/projects/p1/tasks', ipcFetch as Fetch, undefined, { tasks: [] })).toEqual({
      unchanged: false,
      data: { tasks: [] },
      validators: {},
    });
  });

  it('reads a tasks route’s flags as true only for "true" or "1", any case, and its groups’ empty values as none', () => {
    const filters = (query: string) => callFor(`/api/v1/projects/p1/tasks${query}`)!.args.filters;
    expect(filters('')).toEqual({
      collection: 'tasks',
      sprint: [],
      backlog: false,
      release: [],
      component: [],
      status: [],
      type: [],
      priority: [],
      stage: [],
      label: [],
      agent: [],
      only: [],
      ready: false,
      blocked: false,
      in_pr: false,
      with_user: false,
      question_for_you: false,
      archived: false,
      search: undefined,
      sort: undefined,
      offset: undefined,
      limit: undefined,
    });
    // The page's search (ATM-1214), as typed
    expect(filters('?search=config%2A+NOT+file')).toMatchObject({ search: 'config* NOT file' });
    // Its page (ATM-1220): counts as numbers, anything else as it came, for the app to refuse
    expect(filters('?sort=recently_updated&offset=50&limit=25')).toMatchObject({
      sort: 'recently_updated',
      offset: 50,
      limit: 25,
    });
    expect(filters('?offset=-1&limit=x')).toMatchObject({ offset: '-1', limit: 'x' });
    for (const [value, set] of [
      ['true', true],
      ['TRUE', true],
      ['1', true],
      ['', false],
      ['yes', false],
      ['0', false],
      ['false', false],
    ] as const)
      for (const flag of ['backlog', 'ready', 'blocked', 'in_pr', 'with_user', 'question_for_you', 'archived'])
        expect((filters(`?${flag}=${value}`) as Record<string, unknown>)[flag], `${flag}=${value}`).toBe(set);
    // The collection, as the command takes it: the inbox's items when the query names it
    expect(filters('?collection=inbox')).toMatchObject({ collection: 'inbox' });
    expect(
      filters(
        '?release=0.41.0&component=api&type=bug&priority=high&agent=claude%3Aa&label=x&label=y&release=0.42.0&stage=merged',
      ),
    ).toMatchObject({
      release: ['0.41.0', '0.42.0'],
      component: ['api'],
      type: ['bug'],
      priority: ['high'],
      stage: ['merged'],
      agent: ['claude:a'],
      label: ['x', 'y'],
    });
    expect(filters('?release=&type=&status=')).toMatchObject({ release: [], type: [], status: [] });
  });

  it('the documents route without a path is the listing (ATM-765), with its query; with a revision, a document', () => {
    expect(callFor('/api/v1/projects/p1/documents')).toEqual({
      command: 'project_documents',
      args: { workspace: 'default', project: 'p1', q: undefined },
    });
    expect(callFor('/api/v2/workspaces/w/projects/p1/documents?path=&q=read%20me')).toEqual({
      command: 'project_documents',
      args: { workspace: 'w', project: 'p1', q: 'read me' },
    });
    // A revision names a document: the command refuses its empty path, as the route does
    expect(callFor('/api/v1/projects/p1/documents?at=3fa1')).toEqual({
      command: 'document',
      args: { workspace: 'default', project: 'p1', path: '', at: '3fa1' },
    });
  });

  it('a file route without a path asks for the empty one (the command refuses it)', () => {
    expect(callFor('/api/v1/projects/p1/files')!.args.path).toBe('');
    expect(callFor('/api/search')!.args.q).toBe('');
    expect(callFor('/api/v2/workspaces/w/search')!.args.q).toBe('');
  });

  it.each([
    ['not_found', 404],
    ['invalid', 400],
    ['refused', 403],
    ['too_large', 413],
    ['conflict', 409],
    ['failed', 500],
    ['something new', 500],
  ])('a command’s %s error is HTTP %i with its message', async (kind, status) => {
    mockIPC(() => {
      throw { kind, message: `it was ${kind}` };
    });
    const resp = await ipcFetch('/api/projects');
    expect([resp.status, await resp.json()]).toEqual([status, { error: `it was ${kind}` }]);
  });

  it('an error that isn’t the app’s is a 500 with its text', async () => {
    mockIPC(() => {
      throw 'the app went away';
    });
    const resp = await ipcFetch('/api/projects');
    expect([resp.status, await resp.json()]).toEqual([500, { error: 'the app went away' }]);
  });

  it('an image command answering nothing is a 404; a JSON one answering nothing is null', async () => {
    mockIPC(() => null);
    const logo = await ipcFetch('/api/v1/projects/p1/logo');
    expect([logo.status, await logo.json()]).toEqual([404, { error: 'no logo' }]);
    const stats = await ipcFetch('/api/v1/projects/p1/stats');
    expect([stats.status, stats.headers.get('Content-Type'), await stats.json()]).toEqual([
      200,
      'application/json',
      null,
    ]);
  });

  describe('a reload (ATM-768)', () => {
    const reloads = [
      '/api/v2/workspaces/w/projects',
      '/api/projects',
      '/api/v1/projects/p1/tasks?status=todo',
      '/api/v1/projects/p1/claims',
      '/p/p1/worktrees.json',
    ];

    it('gives its command the page’s If-None-Match as `known`, or none', async () => {
      const known: unknown[] = [];
      mockIPC((_command, args) => {
        known.push((args as { known?: string }).known);
        return { tag: '"t1"', body: {} };
      });
      for (const url of reloads) {
        await ipcFetch(url, { headers: { 'If-None-Match': '"t0"' } });
        await ipcFetch(url, { headers: new Headers({ 'If-None-Match': '"t0"' }) });
        await ipcFetch(url);
      }
      expect(known).toEqual(reloads.flatMap(() => ['"t0"', '"t0"', undefined]));
    });

    it('answers its tag as the ETag, and no body as a 304', async () => {
      let body: unknown = { claims: [] };
      mockIPC(() => ({ tag: '"c1"', body }));
      const first = await ipcFetch('/api/v1/projects/p1/claims');
      expect([first.status, first.headers.get('ETag'), await first.json()]).toEqual([200, '"c1"', { claims: [] }]);
      body = null;
      const again = await ipcFetch('/api/v1/projects/p1/claims', { headers: { 'If-None-Match': '"c1"' } });
      expect([again.ok, again.status, again.headers.get('ETag')]).toEqual([false, 304, '"c1"']);
    });

    it('through the client: the tag kept as its validator, then unchanged', async () => {
      const asked: unknown[] = [];
      mockIPC((_command, args) => {
        const known = (args as { known?: string }).known;
        asked.push(known);
        return known === '"t1"' ? { tag: '"t1"', body: null } : { tag: '"t1"', body: { tasks: [] } };
      });
      const first = await fetchFile('/api/v1/projects/p1/tasks', ipcFetch as Fetch);
      expect(first).toEqual({ unchanged: false, data: { tasks: [] }, validators: { etag: '"t1"' } });
      const again = await fetchFile('/api/v1/projects/p1/tasks', ipcFetch as Fetch, { etag: '"t1"' });
      expect(again).toEqual({ unchanged: true });
      expect(asked).toEqual([undefined, '"t1"']);
    });

    it('the other commands are asked as they were, without `known`', async () => {
      const args: unknown[] = [];
      mockIPC((_command, given) => {
        args.push(given);
        return {};
      });
      await ipcFetch('/api/v1/projects/p1/documents?path=a.md', { headers: { 'If-None-Match': '"d0"' } });
      await ipcFetch('/api/v2/workspaces', { headers: { 'If-None-Match': '"w0"' } });
      expect(args).toEqual([{ workspace: 'default', project: 'p1', path: 'a.md', at: undefined }, {}]);
    });
  });

  it('takes its URL as a string, a URL or a Request', async () => {
    const asked: string[] = [];
    mockIPC((command) => {
      asked.push(command);
      return [];
    });
    await ipcFetch('/api/projects');
    await ipcFetch(new URL('http://localhost/api/search?q=x'));
    await ipcFetch(new Request('http://localhost/api/v2/workspaces'));
    expect(asked).toEqual(['list_projects', 'search', 'list_workspaces']);
  });

  // ATM-816: the timeline's routes, a project's and All projects'
  it('maps the timelines to their commands, with their window and a project’s bucket', () => {
    expect(callFor('/api/v2/workspaces/w/projects/p1/timeline?from=2026-11-01&to=2026-11-30&bucket=week')).toEqual({
      command: 'project_timeline',
      args: { workspace: 'w', project: 'p1', from: '2026-11-01', to: '2026-11-30', bucket: 'week' },
    });
    expect(callFor('/api/v1/projects/p1/timeline')).toEqual({
      command: 'project_timeline',
      args: { workspace: 'default', project: 'p1', from: undefined, to: undefined, bucket: undefined },
    });
    expect(callFor('/api/v2/workspaces/w/timeline?from=2026-11-01')).toEqual({
      command: 'timeline',
      args: { workspace: 'w', from: '2026-11-01', to: undefined },
    });
    expect(callFor('/api/timeline?to=2026-11-30')).toEqual({
      command: 'timeline',
      args: { workspace: 'default', from: undefined, to: '2026-11-30' },
    });
    expect(callFor('/api/v2/workspaces/w/timeline/x')).toBeNull();
  });

  // ATM-1133: what is behind a file's lines, in full or at a glance
  it('maps the annotations to their command, with the path, the commit and the lines', () => {
    expect(callFor('/api/v2/workspaces/w/projects/p1/annotations?path=a%2Fb.md&at=abc&lines=3-4')).toEqual({
      command: 'project_annotations',
      args: { workspace: 'w', project: 'p1', path: 'a/b.md', at: 'abc', lines: '3-4' },
    });
    expect(callFor('/api/v2/workspaces/w/projects/p1/annotations?path=a.md')).toEqual({
      command: 'project_annotations',
      args: { workspace: 'w', project: 'p1', path: 'a.md', at: undefined, lines: undefined },
    });
  });
});
