import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Fetch } from '../../src/lib/api/http';
import { addItem, discardItem, loadAsked, restoreItem } from '../../src/lib/api/inbox';

// The inbox's client (lib/api/inbox.ts, ATM-762) alone: the request (http's fetchFile) and the changes' transport
// (review-changes' send) are faked, recording what they were asked; the routes' addresses are http's, kept. The
// modules together: inbox.integration.test.ts
const fakes = vi.hoisted(() => ({
  files: [] as unknown[][],
  answer: { unchanged: true } as unknown,
  sent: [] as unknown[][],
  browserFetch: (() => Promise.resolve(new Response())) as unknown,
}));
vi.mock('../../src/lib/api/http', async (actual) => ({
  ...(await actual()),
  get browserFetch() {
    return fakes.browserFetch;
  },
  fetchFile: async (...args: unknown[]) => (fakes.files.push(args), fakes.answer),
}));
vi.mock('../../src/lib/api/review-changes', () => ({
  send: async (...args: unknown[]) => (fakes.sent.push(args), { ok: true }),
}));

const fetch = (() => Promise.resolve(new Response())) as unknown as Fetch;
const answered = (data: unknown) => {
  fakes.answer = { unchanged: false, data, validators: { etag: '"i1"' } };
};

beforeEach(() => {
  fakes.files = [];
  fakes.sent = [];
  fakes.answer = { unchanged: true };
});

// ATM-814: Asked of you, the questions other projects' inboxes ask about what this one left there
describe('loadAsked', () => {
  const entry = { project: 'p2', project_name: 'ATM', item: { id: 'IN-4', text: 'A bug', state: 'created' } };

  it('asks its route with the validators, by the fetch given or the browser’s', async () => {
    await loadAsked('p1', fetch, { etag: '"a0"' });
    await loadAsked('p1');
    expect(fakes.files).toEqual([
      ['/api/v1/projects/p1/inbox/asked', fetch, { etag: '"a0"' }],
      ['/api/v1/projects/p1/inbox/asked', fakes.browserFetch, undefined],
    ]);
    expect(await loadAsked('p1')).toEqual({ unchanged: true });
  });

  it('each entry with its project and item; anything unexpected left out', async () => {
    answered({
      asked: [
        entry,
        { project: 'p3' },
        null,
        { ...entry, item: { id: 5, text: 'x' } },
        { ...entry, item: { id: 'IN-5' } },
        { ...entry, item: null },
        { ...entry, project_name: 1 },
      ],
    });
    expect(await loadAsked('p1')).toEqual({ unchanged: false, asked: [entry], validators: { etag: '"i1"' } });
    for (const data of [null, {}, { asked: 'x' }]) {
      answered(data);
      expect(await loadAsked('p1')).toMatchObject({ asked: [] });
    }
  });
});

describe('the inbox’s changes', () => {
  it('each is sent as its route under the project’s inbox and its app command, with what it carries', async () => {
    expect(await addItem('p1', 'A note')).toEqual({ ok: true });
    await discardItem('p1', 'IN 1', 'Not now.');
    await restoreItem('p1', 'IN-1');
    const change = (method: string, resource: string, body: unknown, command: string, args: unknown) => [
      'p1',
      { method, area: 'inbox', resource, body, command, args },
    ];
    expect(fakes.sent).toEqual([
      change('POST', '', { text: 'A note' }, 'add_inbox_item', { item: { text: 'A note' } }),
      change('POST', '/IN%201/decisions', { decision: 'discarded', reason: 'Not now.' }, 'decide_inbox_item', {
        id: 'IN 1',
        decision: { decision: 'discarded', reason: 'Not now.' },
      }),
      change('POST', '/IN-1/decisions', { decision: 'restored' }, 'decide_inbox_item', {
        id: 'IN-1',
        decision: { decision: 'restored' },
      }),
    ]);
  });
});
