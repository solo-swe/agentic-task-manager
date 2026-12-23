import { afterEach, describe, expect, it, vi } from 'vitest';
import { FakeDocument } from './browser.fakes';
import {
  fetchFile,
  fetchProjectFile,
  idSegment,
  projectChangeUrl,
  projectFileUrl,
  request,
  reviewUrl,
  reviewsUrl,
  unsavedLiveUrl,
  v1DocumentAtUrl,
  v1FileUrl,
  v1TasksUrl,
  waitForChanges,
  workspacesUrl,
  UNREADABLE_CHANGE,
  type Fetch,
  type Validators,
} from '../../src/lib/api/http';
import { setApiWorkspace } from '../../src/lib/api/workspace';

describe('waitForChanges (ATM-1213)', () => {
  it('asks the workspace’s changes route, uncached, ended by the signal; 204 is an answer, anything else a refusal', async () => {
    for (const [status, answered] of [
      [204, true],
      [404, false],
      [405, false],
    ] as const) {
      const asked: [string, RequestInit | undefined][] = [];
      const fake: Fetch = (input, init) => {
        asked.push([String(input), init]);
        return Promise.resolve(new Response(null, { status }));
      };
      const stop = new AbortController();
      expect(await waitForChanges('work', 'p1', stop.signal, fake)).toBe(answered);
      expect(asked).toEqual([
        ['/api/v2/workspaces/work/changes?project=p1', { signal: stop.signal, cache: 'no-store' }],
      ]);
    }
  });

  it('a request that fails rejects', async () => {
    const fake: Fetch = () => Promise.reject(new Error('offline'));
    await expect(waitForChanges('work', null, new AbortController().signal, fake)).rejects.toThrow('offline');
  });
});

describe('an ID in an API path (ATM-676, audit D7)', () => {
  it('is escaped; ., .. and empty are refused, never a path the URL parser would work out', () => {
    expect(idSegment('a b/c')).toBe('a%20b%2Fc');
    expect(idSegment('CR-1.2')).toBe('CR-1.2');
    for (const id of ['', '.', '..']) expect(() => idSegment(id), id).toThrow("isn't an ID");
    expect(() => v1TasksUrl('..')).toThrow();
    expect(() => projectFileUrl('.', 'claims.json')).toThrow();
    expect(() => reviewUrl('p1', '..')).toThrow();
  });
});

/** A fetch answering `status` with `body` and `headers`, recording what it was asked */
function answering(status: number, body = '', headers: Record<string, string> = {}) {
  const fetchFn = vi.fn<(url: string, init?: RequestInit) => Promise<Response>>(
    async () => new Response(status === 304 ? null : body, { status, headers }),
  );
  return { fetchFn: fetchFn as unknown as Fetch, calls: fetchFn.mock.calls };
}

// request (ATM-745): the one way the dashboard asks atm, its answer the body and tags, unchanged, or why not
describe('request', () => {
  it('sends only what it is given: a GET with its cache mode; a change as JSON with its headers', async () => {
    const plain = answering(200, '{"a":1}');
    expect(await request('/r', { cache: 'no-store' }, plain.fetchFn)).toEqual({
      ok: true,
      unchanged: false,
      status: 200,
      body: { a: 1 },
      etag: null,
      lastModified: null,
    });
    expect(plain.calls[0]).toEqual(['/r', { cache: 'no-store' }]);
    const change = answering(201, '{"id":"c1"}');
    await request('/r', { method: 'POST', body: { x: 1 }, headers: { 'X-Atm-Session': 't' } }, change.fetchFn);
    expect(change.calls[0]).toEqual([
      '/r',
      { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Atm-Session': 't' }, body: '{"x":1}' },
    ]);
    // Headers given, even none, are sent as given
    const none = answering(200, '{}');
    await request('/r', { headers: {} }, none.fetchFn);
    expect(none.calls[0]).toEqual(['/r', { headers: {} }]);
  });

  it('asks with the version it has: a 304 is unchanged; a 304 it didn’t ask for is an error', async () => {
    const asked = answering(304);
    expect(await request('/r', { since: '"v1"' }, asked.fetchFn)).toEqual({ ok: true, unchanged: true, status: 304 });
    expect(asked.calls[0]).toEqual(['/r', { headers: { 'If-None-Match': '"v1"' } }]);
    expect(await request('/r', { headers: { 'If-Modified-Since': 'then' } }, answering(304).fetchFn)).toMatchObject({
      unchanged: true,
    });
    expect(await request('/r', {}, answering(304).fetchFn)).toEqual({ ok: false, status: 304, message: 'HTTP 304' });
  });

  it('reads a success’s tags, and its body as the response gives it', async () => {
    const tagged = answering(200, '[1]', { ETag: '"e"', 'Last-Modified': 'Mon' });
    expect(await request('/r', {}, tagged.fetchFn)).toMatchObject({ body: [1], etag: '"e"', lastModified: 'Mon' });
  });

  it('a refusal is its error, else its status; no answer is status 0 with why; a success that isn’t JSON rejects', async () => {
    expect(await request('/r', {}, answering(409, '{"error":"changed"}').fetchFn)).toEqual({
      ok: false,
      status: 409,
      message: 'changed',
    });
    for (const body of ['{"error":3}', '{}', 'null', 'nope', ''])
      expect(await request('/r', {}, answering(500, body).fetchFn), body).toEqual({
        ok: false,
        status: 500,
        message: 'HTTP 500',
      });
    const down = (async () => {
      throw new Error('network down');
    }) as Fetch;
    expect(await request('/r', {}, down)).toEqual({ ok: false, status: 0, message: 'network down' });
    await expect(request('/r', {}, answering(200, '{').fetchFn)).rejects.toThrow(SyntaxError);
  });

  it('a change atm couldn’t read is a bug: said as one, its detail logged (ATM-1196)', async () => {
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    for (const error of ["the body isn't JSON", 'not this request: missing field `body`']) {
      const answer = await request('/r', { method: 'POST' }, answering(400, JSON.stringify({ error })).fetchFn);
      expect(answer, error).toEqual({ ok: false, status: 400, message: UNREADABLE_CHANGE });
      expect(logged).toHaveBeenLastCalledWith('atm couldn’t read a change the page sent:', error);
    }
    expect(UNREADABLE_CHANGE).toBe('Something went wrong saving this change');
    // Another refusal, or those words with another status, stay as atm said them
    logged.mockClear();
    expect(await request('/r', {}, answering(400, '{"error":"the comment is empty"}').fetchFn)).toMatchObject({
      message: 'the comment is empty',
    });
    expect(await request('/r', {}, answering(500, '{"error":"not this request"}').fetchFn)).toMatchObject({
      message: 'not this request',
    });
    expect(logged).not.toHaveBeenCalled();
    logged.mockRestore();
  });

  it('builds the change routes’ URLs, each ID escaped', () => {
    expect(projectChangeUrl('my w', 'p/1', 'reviews', '/CR-1/comments')).toBe(
      '/api/v2/workspaces/my%20w/projects/p%2F1/reviews/CR-1/comments',
    );
    expect(projectChangeUrl('w', 'p', 'tasks', '')).toBe('/api/v2/workspaces/w/projects/p/tasks');
    expect(workspacesUrl('/w/members')).toBe('/api/v2/workspaces/w/members');
  });
});

// fetchFile (D-5.1): a conditional request past the browser's cache; 304, 404 and the other errors
describe('fetchFile', () => {
  afterEach(() => setApiWorkspace('default'));

  it('asks past the browser’s cache, with the validators given as the conditional headers', async () => {
    const cases: [Validators | undefined, Record<string, string>][] = [
      [undefined, {}],
      [{}, {}],
      [{ etag: '"v1"' }, { 'If-None-Match': '"v1"' }],
      [{ lastModified: 'Wed, 01 Jan 2026 00:00:00 GMT' }, { 'If-Modified-Since': 'Wed, 01 Jan 2026 00:00:00 GMT' }],
      [
        { etag: '"v1"', lastModified: 'Wed, 01 Jan 2026 00:00:00 GMT' },
        { 'If-None-Match': '"v1"', 'If-Modified-Since': 'Wed, 01 Jan 2026 00:00:00 GMT' },
      ],
    ];
    for (const [since, headers] of cases) {
      const { fetchFn, calls } = answering(200, '{}');
      await fetchFile('/a', fetchFn, since);
      expect(calls[0], JSON.stringify(since)).toEqual(['/a', { cache: 'no-store', headers }]);
    }
  });

  it('a 200 is its JSON parsed, with the validators it came with, and none it didn’t', async () => {
    const both = answering(200, '{"a": [1]}', { ETag: '"v2"', 'Last-Modified': 'Thu, 02 Jan 2026 00:00:00 GMT' });
    expect(await fetchFile('/a', both.fetchFn)).toEqual({
      unchanged: false,
      data: { a: [1] },
      validators: { etag: '"v2"', lastModified: 'Thu, 02 Jan 2026 00:00:00 GMT' },
    });
    const none = answering(200, 'null');
    expect(await fetchFile('/a', none.fetchFn)).toEqual({ unchanged: false, data: null, validators: {} });
  });

  it('a 200 that isn’t JSON rejects (empty too)', async () => {
    for (const body of ['', 'body', '{'])
      await expect(fetchFile('/a', answering(200, body).fetchFn), body).rejects.toThrow();
  });

  it('hands the parsed answer through as the response’s json() gives it, the same object (ATM-769)', async () => {
    const answer = { tasks: [{ id: 'T-1' }] };
    const fetchFn = (async () =>
      ({ ok: true, status: 200, headers: new Headers(), json: async () => answer }) as unknown as Response) as Fetch;
    const file = await fetchFile('/a', fetchFn);
    expect(file.unchanged ? null : file.data).toBe(answer);
  });

  it('a 304 after asking is unchanged; without having asked, an error', async () => {
    expect(await fetchFile('/a', answering(304).fetchFn, { etag: '"v1"' })).toEqual({ unchanged: true });
    await expect(fetchFile('/a', answering(304).fetchFn)).rejects.toThrow('HTTP 304');
  });

  it('a 404 is `missing` when given (even empty), else an error; any other error is its status', async () => {
    expect(await fetchFile('/a', answering(404).fetchFn, undefined, [])).toEqual({
      unchanged: false,
      data: [],
      validators: {},
    });
    expect(await fetchFile('/a', answering(404).fetchFn, undefined, null)).toEqual({
      unchanged: false,
      data: null,
      validators: {},
    });
    await expect(fetchFile('/a', answering(404).fetchFn)).rejects.toThrow('HTTP 404');
    for (const status of [400, 403, 413, 500, 503])
      await expect(fetchFile('/a', answering(status).fetchFn, undefined, []), String(status)).rejects.toThrow(
        `HTTP ${status}`,
      );
  });

  it('a failed request rejects as it failed', async () => {
    const fetchFn = (async () => {
      throw new TypeError('network down');
    }) as unknown as Fetch;
    await expect(fetchFile('/a', fetchFn)).rejects.toThrow('network down');
  });

  it('fetchProjectFile asks for the project’s file in the current workspace', async () => {
    const { fetchFn, calls } = answering(200, '{}');
    await fetchProjectFile('a b', 'claims.json', fetchFn, { etag: '"c"' }, {});
    expect(calls[0]).toEqual(['/p/a%20b/claims.json', { cache: 'no-store', headers: { 'If-None-Match': '"c"' } }]);
    setApiWorkspace('w');
    await fetchProjectFile('p1', 'worktrees.json', fetchFn);
    expect(calls[1][0]).toBe('/api/v2/workspaces/w/projects/p1/worktrees');
  });
});

// The transport (ATM-457): the browser's fetch, or in the app the app's commands. Whether the page is in the app is
// read once, when the module loads, so each case loads it anew; the app's IPC transport is ipc.ts's (ipc.test.ts)
const fakes = vi.hoisted(() => ({ tauri: false, asked: [] as string[] }));
vi.mock('@tauri-apps/api/core', () => ({ isTauri: () => fakes.tauri }));
vi.mock('../../src/lib/api/ipc', () => ({
  ipcFetch: async (input: string) => (fakes.asked.push(`ipc ${input}`), new Response('ipc')),
}));
// A remote project's routes (ATM-1039): `/r/…` is one, sent to its machine
vi.mock('../../src/lib/api/remote', () => ({
  remoteRoute: (url: string) => (url.includes('/r/') ? { home: 'box', path: url.split('/r/')[1] } : null),
  remoteFetch: async (route: { path: string }) => (fakes.asked.push(`remote ${route.path}`), new Response('remote')),
}));

describe('browserFetch', () => {
  afterEach(() => {
    fakes.tauri = false;
    fakes.asked = [];
    vi.unstubAllGlobals();
    vi.resetModules();
  });

  it('in the browser, its fetch', async () => {
    vi.stubGlobal('fetch', async (input: string) => (fakes.asked.push(`fetch ${input}`), new Response('net')));
    vi.resetModules();
    const http = await import('../../src/lib/api/http');
    expect(http.inApp).toBe(false);
    expect(await (await http.browserFetch('/a')).text()).toBe('net');
    expect(fakes.asked).toEqual(['fetch /a']);
  });

  it('in the browser, a change is held back while atm speaks another change API, a read never (ATM-1196)', async () => {
    vi.stubGlobal('fetch', async (input: string) => (fakes.asked.push(`fetch ${input}`), new Response('net')));
    vi.resetModules();
    const http = await import('../../src/lib/api/http');
    http.holdChanges('reload');
    for (const method of ['POST', 'PATCH', 'PUT', 'delete']) {
      const held = await http.browserFetch('/c', { method });
      expect([held.status, await held.json()], method).toEqual([426, { error: 'reload' }]);
    }
    expect(await (await http.browserFetch('/a')).text()).toBe('net');
    expect(await (await http.browserFetch('/a', { method: 'HEAD' })).text()).toBe('net');
    http.holdChanges(null);
    expect(await (await http.browserFetch('/c', { method: 'POST' })).text()).toBe('net');
    expect(fakes.asked).toEqual(['fetch /a', 'fetch /a', 'fetch /c']);
  });

  it('in the app, its commands', async () => {
    fakes.tauri = true;
    vi.resetModules();
    const http = await import('../../src/lib/api/http');
    expect(http.inApp).toBe(true);
    expect(await (await http.browserFetch('/a')).text()).toBe('ipc');
    expect(fakes.asked).toEqual(['ipc /a']);
  });

  it('in the app, a remote project’s route goes to its machine, whatever fetch was given (ATM-1039)', async () => {
    fakes.tauri = true;
    vi.resetModules();
    const http = await import('../../src/lib/api/http');
    expect(await (await http.browserFetch('/r/x')).text()).toBe('remote');
    await http.browserFetch(new URL('http://h/r/y'));
    await http.browserFetch(new Request('http://h/r/z'));
    expect(fakes.asked).toEqual(['remote x', 'remote y', 'remote z']);
  });
});

// The review routes' addresses (lib/api/http.ts, ATM-574): the current workspace's, `default`'s the v1 ones
describe('the review routes’ addresses', () => {
  afterEach(() => setApiWorkspace('default'));

  it('a project’s reviews: every filter given, status repeated, none empty', () => {
    expect(reviewsUrl('p1')).toBe('/api/v1/projects/p1/reviews');
    expect(reviewsUrl('p1', { q: '', status: [], author: '' })).toBe('/api/v1/projects/p1/reviews');
    expect(
      reviewsUrl('p 1', {
        q: 'two words',
        status: ['open', 'live'],
        author: 'claude:a',
        reviewer: 'Ana',
        task: 'ATM-1',
        branch: 'dev/1',
      }),
    ).toBe(
      '/api/v1/projects/p%201/reviews?q=two+words&status=open&status=live&author=claude%3Aa&reviewer=Ana&task=ATM-1&branch=dev%2F1',
    );
    setApiWorkspace('my work');
    expect(reviewsUrl('p1', { task: 'T-1' })).toBe('/api/v2/workspaces/my%20work/projects/p1/reviews?task=T-1');
  });

  it('a review’s page: its reference, and the round and the round against when given', () => {
    expect(reviewUrl('p1', 'CR-7')).toBe('/api/v1/projects/p1/reviews/CR-7');
    expect(reviewUrl('p1', 'CR-7', 3)).toBe('/api/v1/projects/p1/reviews/CR-7?round=3');
    expect(reviewUrl('p1', 'CR-7', 3, 1)).toBe('/api/v1/projects/p1/reviews/CR-7?round=3&against=1');
    expect(reviewUrl('p1', 'CR-7', null, 1)).toBe('/api/v1/projects/p1/reviews/CR-7?against=1');
    expect(reviewUrl('p1', 'CR 8/2', null, null)).toBe('/api/v1/projects/p1/reviews/CR%208%2F2');
    // An unsaved live view (ATM-628), its base when one is chosen
    expect(unsavedLiveUrl('p1', null)).toBe('/api/v1/projects/p1/reviews/live');
    expect(unsavedLiveUrl('p1', 'dev/v4')).toBe('/api/v1/projects/p1/reviews/live?base=dev%2Fv4');
    setApiWorkspace('w');
    expect(reviewUrl('p1', 'CR-7', 2)).toBe('/api/v2/workspaces/w/projects/p1/reviews/CR-7?round=2');
  });

  it('a file at a revision: the documents route with the revision', () => {
    expect(v1DocumentAtUrl('p1', 'docs/a b.md', '3fa1')).toBe(
      '/api/v1/projects/p1/documents?path=docs%2Fa%20b.md&at=3fa1',
    );
    expect(v1DocumentAtUrl('p1', 'a.md', 'HEAD~1')).toBe('/api/v1/projects/p1/documents?path=a.md&at=HEAD~1');
    setApiWorkspace('w');
    expect(v1DocumentAtUrl('p1', 'a.md', 'r&1')).toBe('/api/v2/workspaces/w/projects/p1/documents?path=a.md&at=r%261');
  });

  // ATM-672, audit H9: what the browser keeps for good is kept per atm version, the page's own
  it('a file or an image at a revision names atm’s version, so another atm’s answer is another address', () => {
    vi.stubGlobal('document', new FakeDocument().meta('atm-dashboard-version', '0.43.0'));
    try {
      expect(v1DocumentAtUrl('p1', 'a.md', '3fa1')).toBe('/api/v1/projects/p1/documents?path=a.md&at=3fa1&v=0.43.0');
      expect(v1FileUrl('p1', 'a.png', '3fa1')).toBe('/api/v1/projects/p1/files?path=a.png&at=3fa1&v=0.43.0');
      // The working copy's file: asked again each time, no version needed
      expect(v1FileUrl('p1', 'a.png')).toBe('/api/v1/projects/p1/files?path=a.png');
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
