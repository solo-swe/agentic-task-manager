import { afterEach, describe, expect, it, vi } from 'vitest';
import { allTimelineUrl, timelineUrl, type Fetch } from '../../src/lib/api/http';
import { callFor } from '../../src/lib/api/ipc';
import { loadAllTimeline, loadTimeline } from '../../src/lib/api/timeline';
import { setApiWorkspace } from '../../src/lib/api/workspace';

// The timeline's client (lib/api/timeline.ts, ATM-817): its route, and its answer read as far as it is one. The
// transport is stubbed: fetch.
afterEach(() => setApiWorkspace('default'));

const FROM = '2026-11-01T00:00:00.000Z';
const TO = '2026-11-30T00:00:00.000Z';
const answering = (body: unknown, status = 200) =>
  vi.fn(
    async () => new Response(status === 304 ? null : JSON.stringify(body), { status, headers: { ETag: '"t1"' } }),
  ) as unknown as Fetch;

describe('timelineUrl', () => {
  it('the project’s timeline with its window, and the bucket when there is one', () => {
    expect(timelineUrl('p1', FROM, TO)).toBe(
      '/api/v1/projects/p1/timeline?from=2026-11-01T00%3A00%3A00.000Z&to=2026-11-30T00%3A00%3A00.000Z',
    );
    expect(timelineUrl('p1', FROM, TO, 'week')).toMatch(/&bucket=week$/);
    setApiWorkspace('w');
    expect(timelineUrl('p 1', FROM, TO)).toMatch(/^\/api\/v2\/workspaces\/w\/projects\/p%201\/timeline\?from=/);
  });

  it('the app’s command for it (ATM-816)', () => {
    setApiWorkspace('w');
    expect(callFor(timelineUrl('p1', FROM, TO, 'day'))).toEqual({
      command: 'project_timeline',
      args: { workspace: 'w', project: 'p1', from: FROM, to: TO, bucket: 'day' },
    });
  });
});

describe('loadTimeline', () => {
  const full = {
    from: FROM,
    to: TO,
    bucket: null,
    sprints: [{ id: 'S1', name: 'First', state: 'closed', start: FROM, end: TO, due: '', release: '' }],
    releases: [{ id: '1.0', name: '1.0', state: 'released', at: TO, planned: false }],
    tasks: [{ at: FROM, kind: 'started', key: 'T-1', name: 'A' }],
    reviews: [{ reference: 'CR-1', title: 'A', status: 'approved', opened: FROM, decided: TO, rounds: [FROM] }],
    inbox: [{ at: FROM, kind: 'added', id: 'IN-1' }],
  };

  it('each kind, as atm answers it, with its validators', async () => {
    const fetch = answering(full);
    expect(await loadTimeline('p1', FROM, TO, null, fetch)).toEqual({
      unchanged: false,
      timeline: full,
      validators: { etag: '"t1"' },
    });
    expect(fetch).toHaveBeenCalledWith(timelineUrl('p1', FROM, TO, null), expect.anything());
  });

  it('the counts of a bucket', async () => {
    const tasks = [{ start: FROM, started: 2, done: 1 }];
    const result = await loadTimeline('p1', FROM, TO, 'week', answering({ ...full, bucket: 'week', tasks }));
    expect(result).toMatchObject({ timeline: { bucket: 'week', tasks } });
  });

  it('anything unexpected left out: each entry that isn’t one, a list that isn’t one, a bucket that isn’t one', async () => {
    const result = await loadTimeline(
      'p1',
      FROM,
      TO,
      null,
      answering({
        from: 1,
        bucket: 'month',
        sprints: [null, { name: 'No start' }, full.sprints[0]],
        releases: 'none',
        tasks: [{ at: FROM, kind: 'reopened', key: 'T-2' }, { start: FROM, started: '2', done: 1 }, full.tasks[0]],
        reviews: [{ reference: 'CR-2', opened: FROM }, full.reviews[0]],
        inbox: [{ at: FROM, id: 'IN-2' }, full.inbox[0]],
      }),
    );
    expect(result).toEqual({
      unchanged: false,
      timeline: { ...full, releases: [] },
      validators: { etag: '"t1"' },
    });
  });

  it('an answer that isn’t an object: an empty timeline of the window asked for', async () => {
    expect(await loadTimeline('p1', FROM, TO, null, answering([1, 2]))).toMatchObject({
      timeline: { from: FROM, to: TO, bucket: null, sprints: [], releases: [], tasks: [], reviews: [], inbox: [] },
    });
  });

  it('asked again with its validators: a 304 is unchanged; an error rejects', async () => {
    expect(await loadTimeline('p1', FROM, TO, null, answering(null, 304), { etag: '"t1"' })).toEqual({
      unchanged: true,
    });
    await expect(loadTimeline('p1', FROM, TO, null, answering({ error: 'x' }, 400))).rejects.toThrow('HTTP 400');
  });
});

// All projects' (ATM-818)
describe('allTimelineUrl', () => {
  it('the default workspace’s route, or another workspace’s, with the window', () => {
    expect(allTimelineUrl(FROM, TO)).toBe(
      '/api/timeline?from=2026-11-01T00%3A00%3A00.000Z&to=2026-11-30T00%3A00%3A00.000Z',
    );
    setApiWorkspace('w');
    expect(allTimelineUrl(FROM, TO)).toMatch(/^\/api\/v2\/workspaces\/w\/timeline\?from=.*&to=/);
  });

  it('the app’s command for it, in either workspace', () => {
    expect(callFor(allTimelineUrl(FROM, TO))).toEqual({
      command: 'timeline',
      args: { workspace: 'default', from: FROM, to: TO },
    });
    setApiWorkspace('w');
    expect(callFor(allTimelineUrl(FROM, TO))).toEqual({
      command: 'timeline',
      args: { workspace: 'w', from: FROM, to: TO },
    });
  });
});

describe('loadAllTimeline', () => {
  const sprint = { id: 'S1', name: 'First', state: 'closed', start: FROM, end: TO, due: '', release: '1.0' };
  const release = { id: '1.0', name: '1.0', state: 'released', at: TO, planned: false };
  const project = { id: 'p1', name: 'ATM', sprints: [sprint], releases: [release] };

  it('each project with its sprints and releases, and the validators', async () => {
    const fetch = answering({ from: FROM, to: TO, projects: [project] });
    expect(await loadAllTimeline(FROM, TO, fetch)).toEqual({
      unchanged: false,
      timeline: { from: FROM, to: TO, projects: [project] },
      validators: { etag: '"t1"' },
    });
    expect(fetch).toHaveBeenCalledWith(allTimelineUrl(FROM, TO), expect.anything());
  });

  it('anything unexpected left out: a project without an ID or a name, a sprint or release that isn’t one', async () => {
    const result = await loadAllTimeline(
      FROM,
      TO,
      answering({
        projects: [
          null,
          { id: 'p2' },
          { name: 'No ID' },
          { id: 'p3', name: 'Lists', sprints: [{ name: 'No start' }, sprint], releases: 'none' },
          project,
        ],
      }),
    );
    expect(result).toEqual({
      unchanged: false,
      timeline: {
        from: FROM,
        to: TO,
        projects: [{ id: 'p3', name: 'Lists', sprints: [sprint], releases: [] }, project],
      },
      validators: { etag: '"t1"' },
    });
  });

  it('an answer that isn’t an object: no projects; a 304 is unchanged; an error rejects', async () => {
    expect(await loadAllTimeline(FROM, TO, answering('x'))).toMatchObject({ timeline: { projects: [] } });
    expect(await loadAllTimeline(FROM, TO, answering(null, 304), { etag: '"t1"' })).toEqual({ unchanged: true });
    await expect(loadAllTimeline(FROM, TO, answering({ error: 'x' }, 500))).rejects.toThrow('HTTP 500');
  });
});
