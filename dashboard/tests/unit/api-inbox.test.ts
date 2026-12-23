import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Fetch } from '../../src/lib/api/http';
import { loadAsked } from '../../src/lib/api/inbox';

// The inbox's client (lib/api/inbox.ts, ATM-814) alone: the request (http's fetchFile) is faked, recording what it
// was asked; the routes' addresses are http's, kept. The modules together: inbox.integration.test.ts
const fakes = vi.hoisted(() => ({
  files: [] as unknown[][],
  answer: { unchanged: true } as unknown,
  browserFetch: (() => Promise.resolve(new Response())) as unknown,
}));
vi.mock('../../src/lib/api/http', async (actual) => ({
  ...(await actual()),
  get browserFetch() {
    return fakes.browserFetch;
  },
  fetchFile: async (...args: unknown[]) => (fakes.files.push(args), fakes.answer),
}));

const fetch = (() => Promise.resolve(new Response())) as unknown as Fetch;
const answered = (data: unknown) => {
  fakes.answer = { unchanged: false, data, validators: { etag: '"i1"' } };
};

beforeEach(() => {
  fakes.files = [];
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
