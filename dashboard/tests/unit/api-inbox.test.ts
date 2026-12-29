import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Fetch } from '../../src/lib/api/http';
import { loadAsked } from '../../src/lib/api/inbox';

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

  it('each entry as atm answers it; none without an answer', async () => {
    answered({ asked: [entry] });
    expect(await loadAsked('p1')).toEqual({ unchanged: false, asked: [entry], validators: { etag: '"i1"' } });
    answered(null);
    expect(await loadAsked('p1')).toMatchObject({ asked: [] });
  });
});
