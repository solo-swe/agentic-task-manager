// ATM-1256: the project's sprints and releases from their own routes, as the page uses them
import { describe, expect, it, vi } from 'vitest';
import { loadPlan } from '../../src/lib/plan';
import type { Fetch } from '../../src/lib/api/http';

const SPRINTS = { sprints: [{ id: 'S1', state: 'active' }], backlog: 3, from_phases: false };
const RELEASES = { releases: [{ id: '1.0' }] };

function fetching(answers: Record<string, unknown>, failing?: string) {
  return vi.fn((url: string, init?: RequestInit) => {
    void init;
    const route = url.split('/').at(-1)!;
    if (route === failing) return Promise.resolve(new Response('no', { status: 500 }));
    return Promise.resolve(new Response(JSON.stringify(answers[route])));
  });
}

describe('loadPlan', () => {
  it('asks both routes, never from the cache, and reads them as the page uses them', async () => {
    const fetchFn = fetching({ sprints: SPRINTS, releases: RELEASES });
    const plan = await loadPlan('p1', fetchFn as unknown as Fetch);
    expect(fetchFn.mock.calls.map(([url]) => url)).toEqual([
      '/api/v1/projects/p1/sprints',
      '/api/v1/projects/p1/releases',
    ]);
    expect(fetchFn.mock.calls.every(([, init]) => init?.cache === 'no-store')).toBe(true);
    expect(plan.sprints.sprints).toEqual(SPRINTS.sprints);
    expect([plan.sprints.backlog, plan.sprints.derived]).toEqual([3, false]);
    expect(plan.releases).toEqual(RELEASES.releases);
  });

  it('an answer without its list reads as none', async () => {
    const plan = await loadPlan('p1', fetching({ sprints: SPRINTS, releases: {} }) as unknown as Fetch);
    expect(plan.releases).toEqual([]);
  });

  it('either route failing fails both', async () => {
    for (const failing of ['sprints', 'releases'])
      await expect(
        loadPlan('p1', fetching({ sprints: SPRINTS, releases: RELEASES }, failing) as unknown as Fetch),
      ).rejects.toThrow('HTTP 500');
  });
});
