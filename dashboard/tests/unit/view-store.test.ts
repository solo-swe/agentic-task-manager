import { beforeEach, describe, expect, it, vi } from 'vitest';
import { NO_SPRINTS } from '../../src/lib/sprints';
import type { Task } from '../../src/lib/types';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';
import {
  clearView,
  defaultView,
  forgetSavedViews,
  projectKey,
  readView,
  sanitizeView,
  writeView,
  type SavedView,
} from '../../src/lib/view-store';

// Each tab's view of a project (lib/view-store.ts, FR-5, ATM-894). Storage and the per-browser preferences (prefs.ts),
// a task's filter values (filters.ts) and its sprint's key (forecast.ts) are other modules': faked, recording what
// they were asked. Their constants (the filter groups, the views, the ranges) are kept
const fakes = vi.hoisted(() => ({
  stored: { local: {}, session: {} } as Record<string, Record<string, unknown>>,
  prefs: {} as Record<string, unknown>,
  forgotten: [] as string[],
  asked: [] as unknown[][],
}));
vi.mock('../../src/lib/prefs', () => ({
  readStored: (key: string, kept = 'local') => structuredClone((fakes.stored[kept][key] ?? {}) as object),
  writeStored: (key: string, value: object | null, kept = 'local') => {
    if (value === null) delete fakes.stored[kept][key];
    else fakes.stored[kept][key] = structuredClone(value);
  },
  getPref: (key: string, fallback: unknown) => (key in fakes.prefs ? fakes.prefs[key] : fallback),
  forgetStored: (prefix: string) => void fakes.forgotten.push(prefix),
}));
vi.mock('../../src/lib/filters', async (actual) => ({
  ...(await actual()),
  // A task's values in a group: what its `values` field lists for it
  filterValues: (group: string, task: Task, ...rest: unknown[]) => {
    fakes.asked.push(['values', group, task.id, ...rest]);
    return (task as unknown as { values: Record<string, string[]> }).values[group] ?? [];
  },
}));
vi.mock('../../src/lib/forecast', async (actual) => ({
  ...(await actual()),
  sprintKey: (model: unknown, task: Task) => (fakes.asked.push(['sprint', model, task.id]), task.sprint ?? ':backlog'),
}));

beforeEach(() => {
  fakes.stored = { local: {}, session: {} };
  fakes.prefs = {};
  fakes.forgotten = [];
  fakes.asked = [];
});

describe('projectKey', () => {
  it('the tab’s (ATM-894; the browser’s own is ""), then meta.id, else the project name, else a shared default', () => {
    expect(projectKey({ id: 'a1b2c3d4', project: 'Shop' })).toBe('atm-dashboard:tab-view:|id:a1b2c3d4');
    expect(projectKey({ id: 'a1b2c3d4' }, 't3')).toBe('atm-dashboard:tab-view:t3|id:a1b2c3d4');
    expect(projectKey({ project: 'Shop' }, 't3')).toBe('atm-dashboard:tab-view:t3|project:Shop');
    expect(projectKey({ id: '', project: '' })).toBe('atm-dashboard:tab-view:|default');
    expect(projectKey({ id: 7 })).toBe('atm-dashboard:tab-view:|default');
    expect(projectKey(undefined)).toBe('atm-dashboard:tab-view:|default');
  });

  it('the per-project views kept until 0.48.0 are removed, by their prefix', () => {
    forgetSavedViews();
    expect(fakes.forgotten).toEqual(['atm-dashboard:view:']);
  });
});

describe('reading and writing: the window’s session, not the browser’s storage', () => {
  const key = projectKey({ id: 'p1' });
  /** What is in the session under the key, as storage would hold it */
  const stored = (value: unknown) => void (fakes.stored.session[key] = value);

  it('round-trips a view', () => {
    const view: SavedView = {
      filters: {
        sprint: ['Phase 1', ':backlog'],
        release: ['1.0'],
        component: ['api'],
        type: ['feature', 'test'],
        status: [],
        priority: ['P0'],
        stage: ['in_pr'],
        label: ['ux'],
        agent: ['claude:a'],
      },
      version: 2,
      query: 'login',
      tab: 'agents',
      kanban: { groupBySprint: true, showSkipped: true, showAllDone: true },
      listSort: 'priority',
      listGroupBy: 'component',
      listShowClosed: true,
      progressSprint: 'Phase 2',
      filterClosedSprints: true,
      progressRange: '14d',
      graphFiltered: 'dim',
      graphDimDone: true,
      graphAutoFit: false,
      graphFitTarget: 'all',
      graph: { k: 1.5, x: -120, y: 40 },
      agents: { start: 1000, end: 61_000, followEnd: true },
      agentsLive: true,
      activity: { preset: 'custom', from: 1000, to: 5000 },
    };
    writeView(key, view);
    expect(fakes.stored.session[key]).toEqual(view);
    expect(fakes.stored.local).toEqual({});
    expect(readView(key)).toEqual(view);
  });

  it('the Activity period: a preset with a whole negative offset, a custom range only with its ends in order', () => {
    const cases: [unknown, unknown][] = [
      [
        { preset: 'week', offset: -2.4 },
        { preset: 'week', offset: -2 },
      ],
      [{ preset: 'week', offset: 3 }, { preset: 'week' }],
      [{ preset: 'nope' }, { preset: 'all' }],
      [{ preset: 'custom', from: 5, to: 1 }, { preset: 'all' }],
      [{ preset: 'custom', from: 'a', to: 1 }, { preset: 'all' }],
      [null, { preset: 'all' }],
    ];
    for (const [activity, read] of cases) {
      stored({ activity });
      expect(readView(key).activity, JSON.stringify(activity)).toEqual(read);
    }
  });

  it('the graph auto-fits the matches by default; a view saved before T-341 auto-fits unless the graph was moved', () => {
    expect([readView(key).graphAutoFit, readView(key).graphFitTarget]).toEqual([true, 'matches']);
    stored({ graph: { k: 1, x: 5, y: 5 }, graphFitTarget: 'bogus' });
    expect([readView(key).graphAutoFit, readView(key).graphFitTarget]).toEqual([false, 'matches']);
    stored({ graph: { k: 1, x: 5, y: 5 }, graphAutoFit: true });
    expect(readView(key).graphAutoFit).toBe(true);
    stored({ graph: null });
    expect(readView(key).graphAutoFit).toBe(true);
  });

  it('an old view\'s "Active phases only" is dropped quietly; the burndown range defaults to the sprint (T-240, T-243)', () => {
    stored({ progressActive: { only: false }, progressRange: 'decade' });
    const view = readView(key);
    expect(view).not.toHaveProperty('progressActive');
    expect(view.progressRange).toBe('sprint');
  });

  it('a view saved before sprints: its phase filter and focused phase are dropped, "finished phases" means closed sprints, the phase range is the sprint range (SR-7.1, SR-7.4)', () => {
    stored({
      filters: { phase: ['1'], type: ['test'] },
      filterFinishedPhases: true,
      progressPhase: 2,
      progressRange: 'phase',
    });
    const view = readView(key);
    expect(view.filters).not.toHaveProperty('phase');
    expect(view.filters.type).toEqual(['test']);
    expect(view.filterClosedSprints).toBe(true);
    expect(view).not.toHaveProperty('progressPhase');
    // No focused sprint saved: the default, the active one (T-323)
    expect(view.progressSprint).toBe(':active');
    expect(view.progressRange).toBe('sprint');
  });

  it('opens on the active sprint: by default, and for a view saved before version 2 without a Sprint filter (T-323)', () => {
    expect(defaultView().filters.sprint).toEqual([':active']);
    stored({ filters: { sprint: [], type: ['test'] } });
    expect(readView(key).filters.sprint).toEqual([':active']);
    stored({ filters: { sprint: ['Phase 1'] } });
    expect(readView(key).filters.sprint).toEqual(['Phase 1']);
    // Since version 2, no Sprint filter is a choice: all tasks
    stored({ version: 2, filters: { sprint: [] } });
    expect(readView(key).filters.sprint).toEqual([]);
  });

  it("the Progress tab's burndown: the active sprint by default and before version 2; all sprints a choice since", () => {
    expect(defaultView().progressSprint).toBe(':active');
    stored({ progressSprint: null });
    expect(readView(key).progressSprint).toBe(':active');
    stored({ version: 2, progressSprint: null });
    expect(readView(key).progressSprint).toBeNull();
  });

  it('a view saved before sprints keeps "group by phase" as "group by sprint" (SR-7.3)', () => {
    stored({ kanban: { groupByPhase: true } });
    expect(readView(key).kanban.groupBySprint).toBe(true);
  });

  it('projects are kept apart', () => {
    writeView(key, { ...defaultView(), tab: 'progress' });
    expect(readView(projectKey({ id: 'p2' })).tab).toBe('kanban');
  });

  it('nothing stored, or junk, gives the defaults', () => {
    expect(readView(key)).toEqual(defaultView());
    stored({ tab: 'nope', filters: { sprint: [1, '2'], type: 'x' }, kanban: 3, progressSprint: 1 });
    expect(readView(key)).toEqual({
      ...defaultView(),
      filters: { ...defaultView().filters, sprint: ['2'] },
    });
  });

  it('a malformed graph position is ignored', () => {
    for (const graph of [{ k: 0, x: 0, y: 0 }, { k: 1, x: 'a', y: 0 }, { k: 1, x: 0 }, 'x']) {
      stored({ graph });
      expect(readView(key).graph).toBeNull();
    }
  });

  it('a malformed agents time range is ignored', () => {
    for (const agents of [{ start: 5, end: 5 }, { start: 'a', end: 9 }, { start: 1 }, 'x']) {
      stored({ agents });
      expect(readView(key).agents).toBeNull();
    }
  });

  it('clearView forgets the project', () => {
    writeView(key, { ...defaultView(), tab: 'graph' });
    clearView(key);
    expect(key in fakes.stored.session).toBe(false);
    expect(readView(key).tab).toBe('kanban');
  });

  it('the old per-browser "group by phase" choice seeds projects that have no saved view yet', () => {
    fakes.prefs.kanbanGroupByPhase = true;
    expect(readView(key).kanban.groupBySprint).toBe(true);
    writeView(key, { ...defaultView(), kanban: { groupBySprint: false, showSkipped: false, showAllDone: false } });
    expect(readView(key).kanban.groupBySprint).toBe(false);
  });
});

describe('sanitizeView', () => {
  /** A task with the values filters.ts would give it in each group (faked), and its sprint */
  const task = (id: string, values: Record<string, string[]>, sprint?: string) =>
    ({ id, values, ...(sprint ? { sprint } : {}) }) as unknown as Task;
  const tasks = [
    task(
      'T-1',
      {
        sprint: ['Phase 0'],
        release: ['1.0'],
        component: ['api'],
        type: ['feature'],
        status: ['done'],
        priority: ['P2'],
        stage: ['done'],
        label: ['ux'],
        agent: ['claude:a'],
      },
      'Phase 0',
    ),
    task('T-2', { sprint: ['Phase 1'], type: ['test'], status: ['todo'], priority: ['P2'] }, 'Phase 1'),
  ];
  const vocab = DEFAULT_VOCABULARY;
  const model = NO_SPRINTS;

  it('asks each task’s values in each group, and its sprint, of the vocabulary and the sprints given', () => {
    sanitizeView(defaultView(), [tasks[1]], vocab, model);
    expect(fakes.asked).toContainEqual(['values', 'label', 'T-2', vocab, model]);
    expect(fakes.asked).toContainEqual(['sprint', model, 'T-2']);
  });

  it('drops filter values and a focused sprint the tasks no longer have', () => {
    const view: SavedView = {
      ...defaultView(),
      filters: {
        sprint: ['Phase 0', 'Phase 5'],
        release: ['1.0', '0.9'],
        component: ['api', 'gone'],
        type: ['feature', 'docs'],
        status: ['todo', 'blocked'],
        priority: ['P2', 'P0'],
        stage: ['done', 'merged'],
        label: ['ux', 'gone'],
        agent: ['claude:a', 'claude:gone'],
      },
      progressSprint: 'Phase 5',
    };
    expect(sanitizeView(view, tasks, vocab, model)).toEqual({
      ...view,
      filters: {
        sprint: ['Phase 0'],
        release: ['1.0'],
        component: ['api'],
        type: ['feature'],
        status: ['todo'],
        priority: ['P2'],
        stage: ['done'],
        label: ['ux'],
        agent: ['claude:a'],
      },
      progressSprint: null,
    });
  });

  it('keeps everything that still exists', () => {
    const view: SavedView = {
      ...defaultView(),
      filters: { ...defaultView().filters, sprint: ['Phase 1'] },
      progressSprint: 'Phase 0',
    };
    expect(sanitizeView(view, tasks, vocab, model)).toEqual(view);
  });

  it('keeps "the active sprint" while none is active: it applies again once one starts (T-323)', () => {
    expect(sanitizeView(defaultView(), tasks, vocab, model).filters.sprint).toEqual([':active']);
  });
});
