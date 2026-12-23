import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FakeDocument } from './browser.fakes';
import { askedUrl, type Fetch } from '../../src/lib/api/http';
import { addItem, discardItem, loadAsked, restoreItem } from '../../src/lib/api/inbox';
import { callFor } from '../../src/lib/api/ipc';
import { setApiWorkspace } from '../../src/lib/api/workspace';

// The inbox's client (lib/api/inbox.ts, ATM-762) with the modules under it together: its address in the page's
// (lib/address.ts), the changes' transport (lib/api/review-changes.ts) and the app's commands (lib/api/ipc.ts). Only
// fetch and the IPC are stubbed. Its own unit tests are api-inbox.test.ts.
const where = vi.hoisted(() => ({ app: false }));
vi.mock('../../src/lib/api/http', async (actual) => ({
  ...(await actual()),
  get inApp() {
    return where.app;
  },
}));

const TOKEN = 'b'.repeat(64);
/** The page, with the server's session token in it, or none */
function withToken(token: string | null) {
  vi.stubGlobal('document', new FakeDocument().meta('atm-session', token));
}

beforeEach(() => {
  where.app = false;
  withToken(TOKEN);
});
afterEach(() => {
  vi.unstubAllGlobals();
  clearMocks();
  setApiWorkspace('default');
  withToken(null);
});

// ATM-814: Asked of you, the questions other projects' inboxes ask about what this one left there
describe('loadAsked', () => {
  const asked = (body: unknown) =>
    vi.fn(
      async () => new Response(JSON.stringify(body), { status: 200, headers: { ETag: '"a1"' } }),
    ) as unknown as Fetch;
  const entry = { project: 'p2', project_name: 'ATM', item: { id: 'IN-4', text: 'A bug', state: 'created' } };

  it('its route and command: under the project’s inbox', () => {
    expect(askedUrl('p1')).toBe('/api/v1/projects/p1/inbox/asked');
    setApiWorkspace('w');
    expect(askedUrl('p1')).toBe('/api/v2/workspaces/w/projects/p1/inbox/asked');
    expect(callFor('/api/v2/workspaces/w/projects/p1/inbox/asked')).toEqual({
      command: 'inbox_asked',
      args: { workspace: 'w', project: 'p1' },
    });
    expect(callFor('/api/v1/projects/p1/inbox/asked/x')).toBeNull();
  });

  it('each entry with its project and item; anything unexpected left out; a 304 is unchanged', async () => {
    const result = await loadAsked(
      'p1',
      asked({ asked: [entry, { project: 'p3' }, null, { ...entry, item: { id: 5 } }, { ...entry, project_name: 1 }] }),
    );
    expect(result).toEqual({ unchanged: false, asked: [entry], validators: { etag: '"a1"' } });
    expect(await loadAsked('p1', asked({}))).toMatchObject({ asked: [] });
    const fetch = vi.fn(async () => new Response(null, { status: 304 })) as unknown as Fetch;
    expect(await loadAsked('p1', fetch, { etag: '"a1"' })).toEqual({ unchanged: true });
  });
});

describe('the inbox’s changes', () => {
  it('in the browser, each is its route under the project’s inbox, with the page’s token, as JSON', async () => {
    const fetch = vi.fn<(url: string, init?: RequestInit) => Promise<Response>>(
      async () => new Response(JSON.stringify({ item: { id: 'IN-1' } }), { status: 200 }),
    );
    vi.stubGlobal('fetch', fetch);
    await addItem('p1', 'A note');
    await discardItem('p1', 'IN-1', 'Not now.');
    await restoreItem('p1', 'IN-1');
    const inbox = '/api/v2/workspaces/default/projects/p1/inbox';
    expect(fetch.mock.calls.map(([url, init]) => [url, init!.method, JSON.parse(String(init!.body))])).toEqual([
      [inbox, 'POST', { text: 'A note' }],
      [`${inbox}/IN-1/decisions`, 'POST', { decision: 'discarded', reason: 'Not now.' }],
      [`${inbox}/IN-1/decisions`, 'POST', { decision: 'restored' }],
    ]);
    expect((fetch.mock.calls[0][1]!.headers as Record<string, string>)['X-Atm-Session']).toBe(TOKEN);
  });

  it('a refusal says why; without the page’s token nothing is sent', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => new Response(JSON.stringify({ error: 'no such item' }), { status: 404 })),
    );
    expect(await restoreItem('p1', 'IN-9')).toEqual({ ok: false, message: 'no such item' });
    withToken(null);
    const fetch = vi.fn();
    vi.stubGlobal('fetch', fetch);
    expect(await addItem('p1', 'x')).toEqual({
      ok: false,
      message: 'This page wasn’t served by atm, so it can’t change the inbox.',
    });
    // Only the dev server asked for its token (a test runs as development does): no change sent
    expect(fetch.mock.calls.map(([url]) => url)).toEqual(['/__dev/atm-session']);
  });

  it('in the app, each is the app’s command, with the workspace and project', async () => {
    where.app = true;
    const calls: [string, unknown][] = [];
    mockIPC((command, args) => {
      calls.push([command, args]);
      return { item: { id: 'IN-1' } };
    });
    setApiWorkspace('w');
    await addItem('p1', 'A note');
    await discardItem('p1', 'IN-1', 'Not now.');
    await restoreItem('p1', 'IN-1');
    const at = { workspace: 'w', project: 'p1' };
    expect(calls).toEqual([
      ['add_inbox_item', { ...at, item: { text: 'A note' } }],
      ['decide_inbox_item', { ...at, id: 'IN-1', decision: { decision: 'discarded', reason: 'Not now.' } }],
      ['decide_inbox_item', { ...at, id: 'IN-1', decision: { decision: 'restored' } }],
    ]);
  });
});
