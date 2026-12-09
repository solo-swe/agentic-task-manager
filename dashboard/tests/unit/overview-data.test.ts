import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AgentLane, AgentTimeline } from '../../src/lib/agents';
import type { Claim, ClaimMap } from '../../src/lib/claims';
import type { ProjectEntry } from '../../src/lib/load';
import {
  combinedTimeline,
  loadProjectSources,
  mergedTasks,
  overviewBurndown,
  progressRows,
  projectOfWorker,
  projectTasks,
  velocityOf,
  withArchive,
  type ProjectSource,
} from '../../src/lib/overview-data';
import type { OverviewProgress, ProjectSummary } from '$generated/types';
import { summary } from './summary.helpers';
import type { Task } from '../../src/lib/types';
import { DEFAULT_VOCABULARY, type Vocabulary } from '../../src/lib/vocab';
import { NO_SPRINTS } from '../../src/lib/sprints';
import { vocabulary, withKinds } from './views';

// The overview's data across projects (lib/overview-data.ts). Loading a project's tasks, archive and claims (load.ts,
// claims.ts), one project's agent timeline (agents.ts) and the median (insights.ts) are other modules': faked, recording
// what they were asked
const fakes = vi.hoisted(() => ({
  asked: [] as unknown[][],
  tasks: new Map<string, unknown>(),
  archives: new Map<string, unknown>(),
  claims: new Map<string, unknown>(),
  timelines: new Map<unknown, unknown>(),
}));
const answer = (map: Map<string, unknown>, id: string) => {
  const a = map.get(id);
  return a instanceof Error ? Promise.reject(a) : Promise.resolve(a);
};
vi.mock('../../src/lib/load', () => ({
  loadTasks: (id: string, ...rest: unknown[]) => (fakes.asked.push(['tasks', id, ...rest]), answer(fakes.tasks, id)),
  loadArchive: (id: string, ...rest: unknown[]) => (
    fakes.asked.push(['archive', id, ...rest]),
    answer(fakes.archives, id)
  ),
}));
vi.mock('../../src/lib/claims', () => ({
  loadClaims: (id: string, ...rest: unknown[]) => (fakes.asked.push(['claims', id, ...rest]), answer(fakes.claims, id)),
}));
vi.mock('../../src/lib/agents', () => ({
  UNATTRIBUTED: '',
  agentTimeline: (tasks: unknown, claims: unknown, now: number) => (
    fakes.asked.push(['timeline', tasks, claims, now]),
    fakes.timelines.get(tasks) ?? null
  ),
}));
vi.mock('../../src/lib/insights', () => ({
  median: (values: number[]) => (values.length ? values.reduce((a, b) => a + b, 0) : null),
}));

beforeEach(() => {
  fakes.asked = [];
  fakes.tasks.clear();
  fakes.archives.clear();
  fakes.claims.clear();
  fakes.timelines.clear();
});

const NOW = Date.parse('2026-01-02T12:00:00Z');
const project = (id: string, missing = false): ProjectEntry => ({
  id,
  name: id.toUpperCase(),
  path: `/${id}`,
  missing,
  summary: null,
});
const task = (id: string, by: string, start: string, end: string | null, status = 'done'): Task =>
  ({
    id,
    name: `Task ${id}`,
    type: 'feature',
    status: end ? status : 'in_progress',
    started_by: by,
    started_at: start,
    completed_at: end ?? undefined,
  }) as Task;
/** A project's source as atm serves it: its tasks with their kinds in its vocabulary */
const source = (
  p: ProjectEntry,
  tasks: Task[],
  claims = new Map<string, Claim>(),
  vocab: Vocabulary = DEFAULT_VOCABULARY,
): ProjectSource => ({ project: p, tasks: withKinds(tasks, vocab), claims, vocab, sprints: NO_SPRINTS, releases: [] });

describe('combinedTimeline', () => {
  const MIN = 60_000;
  /** A lane of one project's timeline, as agents.ts would give it */
  const lane = (
    agent: string,
    bars: [string, number, number, boolean?][],
    more: Partial<AgentLane> = {},
  ): AgentLane => ({
    agent,
    bars: bars.map(([id, start, end, live = false]) => ({ task: { id } as Task, start, end, live, stretch: 0 })),
    matches: true,
    done: bars.filter((b) => !b[3]).length,
    medianMinutes: null,
    current: bars.filter((b) => b[3]).map(([id]) => ({ id }) as Task),
    lastActive: Math.max(...bars.map((b) => b[2])),
    ...more,
  });
  /** A project's source whose timeline, as agents.ts gives it, is `lanes` (none: no timeline) */
  const timed = (id: string, lanes: AgentLane[] | null): ProjectSource => {
    const s = source(project(id), [task('T-1', 'x', '2026-01-02T08:00:00Z', null)]);
    if (lanes) fakes.timelines.set(s.tasks, { start: 0, end: 0, lanes } satisfies AgentTimeline);
    return s;
  };

  it('asks each project’s timeline of its tasks and claims, at the time given', () => {
    const claims: ClaimMap = new Map();
    const a = { ...timed('a', null), claims };
    combinedTimeline([a], NOW);
    expect(fakes.asked).toEqual([['timeline', a.tasks, claims, NOW]]);
  });

  it('one lane per agent across projects; bars name their project and are keyed by it, in time order', () => {
    const timeline = combinedTimeline(
      [
        timed('b', [
          lane('Ada', [['T-1', 100 * MIN, 130 * MIN]]),
          lane('claude:x', [['T-2', 150 * MIN, 200 * MIN, true]]),
        ]),
        timed('a', [lane('Ada', [['T-1', 10 * MIN, 70 * MIN]])]),
      ],
      NOW,
    )!;
    expect(timeline.lanes.map((l) => l.agent)).toEqual(['claude:x', 'Ada']);
    const ada = timeline.lanes[1];
    expect(ada.bars.map((b) => b.key)).toEqual(['a/T-1', 'b/T-1']);
    expect(ada.bars.map((b) => b.project)).toEqual([
      { id: 'a', name: 'A' },
      { id: 'b', name: 'B' },
    ]);
    expect(ada.projects).toEqual(['A', 'B']);
    expect(ada.done).toBe(2);
    expect(ada.lastActive).toBe(130 * MIN);
    // The median (faked: the sum) of the finished bars' minutes
    expect(ada.medianMinutes).toBe(90);
    expect(timeline.lanes[0].medianMinutes).toBeNull();
    expect(timeline.lanes[0].current.map((t) => t.id)).toEqual(['T-2']);
    expect([timeline.start, timeline.end]).toEqual([10 * MIN, 200 * MIN]);
  });

  it('a lane met again adds its current tasks and keeps the latest activity', () => {
    const timeline = combinedTimeline(
      [
        timed('a', [lane('Ada', [['T-1', 0, 50 * MIN, true]])]),
        timed('b', [lane('Ada', [['T-3', 10 * MIN, 20 * MIN, true]])]),
      ],
      NOW,
    )!;
    expect(timeline.lanes[0].current.map((t) => t.id)).toEqual(['T-1', 'T-3']);
    expect(timeline.lanes[0].lastActive).toBe(50 * MIN);
  });

  it('no timeline anywhere: none', () => {
    expect(combinedTimeline([timed('a', null)], NOW)).toBeNull();
    expect(combinedTimeline([], NOW)).toBeNull();
  });

  it('tasks without an agent stay last, whatever their activity', () => {
    const timeline = combinedTimeline(
      [timed('a', [lane('', [['T-9', 0, 500 * MIN]]), lane('Ada', [['T-1', 0, 10 * MIN]])])],
      NOW,
    )!;
    expect(timeline.lanes.map((l) => l.agent)).toEqual(['Ada', '']);
  });
});

describe('mergedTasks (T-328)', () => {
  it('every project’s tasks as one project’s: keyed by project, each with its status and atm’s kind, claims re-keyed', () => {
    // A project naming its own statuses: "shipped" is done
    const vocab = vocabulary({
      statuses: [
        { id: 'open', label: 'Open', kind: 'todo' },
        { id: 'doing', label: 'Doing', kind: 'active' },
        { id: 'shipped', label: 'Shipped', kind: 'done' },
      ],
    });
    const claim: Claim = {
      task: 'T-2',
      agent: 'claude:x',
      branch: null,
      claimed_at: '2026-01-02T11:00:00Z',
      lease_expires_at: '2026-01-02T13:00:00Z',
    };
    const merged = mergedTasks([
      source(project('a'), [task('T-1', 'Ada', '2026-01-02T08:00:00Z', '2026-01-02T09:00:00Z')]),
      source(
        project('b'),
        [
          { ...task('T-1', 'Bo', '2026-01-02T08:00:00Z', '2026-01-02T09:00:00Z'), status: 'shipped' },
          { ...task('T-2', 'claude:x', '2026-01-02T11:00:00Z', null), status: 'doing' },
        ],
        new Map([['T-2', claim]]),
        vocab,
      ),
    ]);
    // The charts go by kind: the statuses stay each project's own
    expect(merged.tasks.map((t) => [t.id, t.status, t.derived?.kind])).toEqual([
      ['A: T-1', 'done', 'done'],
      ['B: T-1', 'shipped', 'done'],
      ['B: T-2', 'doing', 'active'],
    ]);
    expect([...merged.claims.keys()]).toEqual(['B: T-2']);
    expect(merged.claims.get('B: T-2')?.task).toBe('B: T-2');
    expect(merged.origin.get('B: T-1')).toEqual({ project: project('b'), id: 'T-1' });
  });

  it('projectTasks: by project, for the Activity charts (type = project, worker = project · agent) (T-328 review)', () => {
    const merged = mergedTasks([
      source(project('a'), [task('T-1', 'claude:x', '2026-01-02T08:00:00Z', '2026-01-02T09:00:00Z')]),
      source(project('b'), [{ ...task('T-1', '', '2026-01-02T08:00:00Z', null), started_by: undefined }]),
    ]);
    const tasks = projectTasks(merged);
    expect(tasks.map((t) => [t.id, t.type, t.started_by])).toEqual([
      ['A: T-1', 'A', 'A · claude:x'],
      ['B: T-1', 'B', 'B · '],
    ]);
    expect(tasks.map((t) => projectOfWorker(t.started_by!))).toEqual(['A', 'B']);
    expect(projectOfWorker('no separator')).toBe('no separator');
  });
});

// The overview's Progress tab from the projects' summaries (ATM-722): atm's figures (atm-lib's stats::overview, tested
// there), added up and laid out here
describe('the overview’s Progress from summaries (T-329, ATM-722)', () => {
  const DAY = 86_400_000;
  const today = Math.floor(NOW / DAY);
  const withProgress = (id: string, progress: Partial<OverviewProgress>, fields: Partial<ProjectSummary> = {}) => ({
    ...project(id),
    summary: summary({
      ...fields,
      progress: { done: 0, total: 0, open_releases: [], done_days: [], burndown: [], forecast: null, ...progress },
    }),
  });

  it('a row per project with a summary: its done of total, its active sprint and open releases, as atm counts them', () => {
    const active = {
      id: 'Two',
      state: 'active' as const,
      due: null,
      release: null,
      done: 1,
      total: 2,
      percent: 50,
      goal: 'Ship it',
      days_left: 3,
    };
    const rows = progressRows([
      withProgress(
        'a',
        { done: 2, total: 3, open_releases: [{ id: '1.0', name: 'First', done: 1, total: 2 }] },
        { active_sprint: active },
      ),
      withProgress('b', { done: 1, total: 1 }),
      project('c'),
    ]);
    expect(rows.map((r) => [r.project.id, r.done, r.total])).toEqual([
      ['a', 2, 3],
      ['b', 1, 1],
    ]);
    expect(rows[0].sprint && [rows[0].sprint.id, rows[0].sprint.days_left]).toEqual(['Two', 3]);
    expect(rows[0].releases).toEqual([{ id: '1.0', name: 'First', done: 1, total: 2 }]);
    expect([rows[1].sprint, rows[1].releases]).toEqual([undefined, []]);
  });

  it('velocity: done per day, week or month, split by project, from atm’s days with completions', () => {
    const projects = [
      withProgress('a', {
        done_days: [
          [today - 1, 1],
          [today - 9, 1],
        ],
      }),
      withProgress('b', {
        done_days: [
          [today - 1, 2],
          [today - 40, 1],
        ],
      }),
    ];
    const week = velocityOf(projects, NOW, 'week');
    expect(week.bars).toHaveLength(10);
    expect(week.bars.slice(-2).map((b) => b.byProject)).toEqual([
      [1, 0],
      [1, 2],
    ]);
    expect(week.bars[9]).toMatchObject({ start: NOW - 7 * DAY, total: 3 });
    expect(week.average).toBe(0.5);
    const months = velocityOf(projects, NOW, 'month');
    expect(months.bars.map((b) => b.total)).toEqual([0, 0, 0, 0, 1, 4]);
  });

  it('one burndown: each day’s scope and remaining added up, and the work left in all of them, one after another', () => {
    const projects = [
      withProgress('a', {
        burndown: [
          [today - 1, 4, 3],
          [today, 4, 2],
        ],
        forecast: { minutes: { likely: 30, low: 20, high: 40 }, waiting: 1 },
      }),
      withProgress('b', {
        burndown: [[today, 2, 2]],
        forecast: { minutes: { likely: 10, low: 10, high: 10 }, waiting: 0 },
      }),
    ];
    const b = overviewBurndown(projects, NOW);
    expect(b.points.map((p) => [p.scope, p.remaining])).toEqual([
      [4, 3],
      [6, 4],
    ]);
    expect(b.points.at(-1)!.t).toBe(NOW);
    expect(b.forecast).toEqual({
      from: { t: NOW, remaining: 4 },
      to: { t: NOW + 40 * 60_000, remaining: 1 },
      range: { low: NOW + 30 * 60_000, high: NOW + 50 * 60_000 },
    });
    // A range: only what comes after its start
    expect(overviewBurndown(projects, NOW, NOW - 1).points).toHaveLength(1);
    // Nothing timed anywhere: nothing to draw
    expect(overviewBurndown([withProgress('c', {})], NOW)).toEqual({ points: [], untimed: true });
  });
});

describe('loadProjectSources', () => {
  const fetchFn = (() => Promise.resolve(new Response())) as unknown as typeof fetch;
  const live = [task('T-2', 'Ada', '2026-01-02T08:00:00Z', null)];
  const archived = [
    task('T-1', 'Ada', '2026-01-01T08:00:00Z', '2026-01-01T09:00:00Z'),
    { ...task('T-2', 'Ada', '2026-01-01T08:00:00Z', '2026-01-01T09:00:00Z'), name: 'Old copy' },
  ];
  const vocab = vocabulary({});
  const sprints = { ...NO_SPRINTS };
  const loaded = (tasks: Task[], etag = '"t1"') => ({
    unchanged: false,
    loaded: { tasks, vocab, sprints, releases: [{ id: '1.0' }], meta: { project: 'A' } },
    validators: { etag },
  });
  const UNCHANGED = { unchanged: true };
  const claims: ClaimMap = new Map();

  it('loads each present project’s tasks, archive and claims, by the fetch given, with the last validators', async () => {
    fakes.tasks.set('a', loaded(live));
    fakes.archives.set('a', { unchanged: false, tasks: archived, validators: { etag: '"a1"' } });
    fakes.claims.set('a', claims);
    const sources = await loadProjectSources([project('a'), project('gone', true)], [], fetchFn);
    expect(fakes.asked).toEqual([
      ['tasks', 'a', fetchFn, undefined],
      ['archive', 'a', fetchFn, undefined],
      ['claims', 'a', fetchFn],
    ]);
    expect(sources).toEqual([
      {
        project: project('a'),
        // The live copy wins over the archived one
        tasks: [live[0], archived[0]],
        claims,
        vocab,
        sprints,
        releases: [{ id: '1.0' }],
        meta: { project: 'A' },
        live,
        archived,
        validators: { etag: '"t1"' },
        archiveValidators: { etag: '"a1"' },
      },
    ]);
    // Asked again, with the validators of that load
    fakes.asked = [];
    await loadProjectSources([project('a')], sources, fetchFn);
    expect(fakes.asked.slice(0, 2)).toEqual([
      ['tasks', 'a', fetchFn, { etag: '"t1"' }],
      ['archive', 'a', fetchFn, { etag: '"a1"' }],
    ]);
  });

  it('both unchanged: what it had, with the fresh claims and project; with nothing before, left out', async () => {
    const before = { ...source(project('a'), live), validators: { etag: '"1"' } };
    const fresh: ClaimMap = new Map([['T-2', {} as Claim]]);
    fakes.tasks.set('a', UNCHANGED);
    fakes.archives.set('a', UNCHANGED);
    fakes.claims.set('a', fresh);
    const renamed = { ...project('a'), name: 'Renamed' };
    expect(await loadProjectSources([renamed], [before], fetchFn)).toEqual([
      { ...before, project: renamed, claims: fresh },
    ]);
    expect(await loadProjectSources([renamed], [], fetchFn)).toEqual([]);
  });

  it('the tasks unchanged, the archive changed: the last live tasks with the new archive', async () => {
    const before = { ...source(project('a'), live), live, validators: { etag: '"t1"' }, archiveValidators: {} };
    fakes.tasks.set('a', UNCHANGED);
    fakes.archives.set('a', { unchanged: false, tasks: archived, validators: { etag: '"a2"' } });
    fakes.claims.set('a', claims);
    const [source_] = await loadProjectSources([project('a')], [before], fetchFn);
    expect(source_.tasks).toEqual([live[0], archived[0]]);
    expect([source_.vocab, source_.validators, source_.archiveValidators]).toEqual([
      before.vocab,
      { etag: '"t1"' },
      { etag: '"a2"' },
    ]);
    // Kept from before it had its own copy of the live tasks: its tasks
    const older = { ...source(project('a'), live), validators: {} };
    const [again] = await loadProjectSources([project('a')], [older], fetchFn);
    expect(again.live).toBe(older.tasks);
    // The tasks unchanged with nothing before: left out
    expect(await loadProjectSources([project('a')], [], fetchFn)).toEqual([]);
  });

  it('the tasks changed, the archive unchanged: the archive from the last load', async () => {
    const before = { ...source(project('a'), live), archived, archiveValidators: { etag: '"a1"' } };
    fakes.tasks.set('a', loaded(live, '"t2"'));
    fakes.archives.set('a', UNCHANGED);
    fakes.claims.set('a', claims);
    const [source_] = await loadProjectSources([project('a')], [before], fetchFn);
    expect(source_.archived).toBe(archived);
    expect(source_.archiveValidators).toEqual({ etag: '"a1"' });
    // Nothing archived before: none
    const [fresh] = await loadProjectSources([project('a')], [], fetchFn);
    expect([fresh.archived, fresh.archiveValidators]).toEqual([[], undefined]);
  });

  it('a project that fails to load keeps what it had, or is left out; the failure is logged', async () => {
    const before = source(project('b'), live);
    fakes.tasks.set('b', new Error('HTTP 500'));
    fakes.archives.set('b', UNCHANGED);
    fakes.claims.set('b', claims);
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    expect(await loadProjectSources([project('b')], [], fetchFn)).toEqual([]);
    expect(await loadProjectSources([project('b')], [before], fetchFn)).toEqual([before]);
    expect(error).toHaveBeenCalledWith("Loading b's tasks for the overview failed:", expect.any(Error));
    error.mockRestore();
  });

  it('withArchive: the live tasks, then the archived ones they lack; nothing archived, the same list', () => {
    const live = [task('T-2', 'Ada', '2026-01-02T08:00:00Z', null)];
    expect(withArchive(live, [])).toBe(live);
    expect(
      withArchive(live, [task('T-1', 'Ada', '2026-01-01T08:00:00Z', '2026-01-01T09:00:00Z')]).map((t) => t.id),
    ).toEqual(['T-2', 'T-1']);
  });
});
