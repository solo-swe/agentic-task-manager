import { describe, expect, it } from 'vitest';
import type { Sprint } from '$generated/api';
import {
  ACTIVE,
  BACKLOG,
  emptyFilters,
  FILTER_GROUPS,
  filterOptions,
  filterTasks,
  filterValues,
  isActive,
  shownSprintOptions,
  sprintSelection,
  toggleFilter,
  type FilterGroup,
  type Filters,
} from '../../src/lib/filters';
import type { Component } from '../../src/lib/components';
import { NO_SPRINTS, type SprintModel } from '../../src/lib/sprints';
import type { OfferedValues } from '../../src/lib/tally';
import type { Task, TasksFile } from '../../src/lib/types';
import { DEFAULT_VOCABULARY, type Vocabulary } from '../../src/lib/vocab';
import { sprintModel, vocabulary, withKinds, withLinks } from './views';
import standardFile from '../fixtures/standard.json';
import edgeFile from '../fixtures/edge-cases.json';
import sprintsFile from '../fixtures/sprints.json';

describe('shownSprintOptions (SR-7.1)', () => {
  const sprints = (n: number) => Array.from({ length: n }, (_, i) => ({ value: `S${i}`, label: `S${i}` }));
  const values = (r: { shown: { value: string }[] }) => r.shown.map((o) => o.value);

  it('lists every sprint when there are few', () => {
    const r = shownSprintOptions(sprints(6), new Set(['S0']), new Set(), false);
    expect(values(r)).toEqual(['S0', 'S1', 'S2', 'S3', 'S4', 'S5']);
    expect(r).toMatchObject({ closed: 0, hidden: 0 });
  });

  it('with many, only the open ones and any selected closed one; the toggle shows the rest', () => {
    const closed = new Set(['S3', 'S4', 'S5', 'S6', 'S7', 'S8', 'S9']);
    const r = shownSprintOptions(sprints(10), closed, new Set(['S5']), false);
    expect(values(r)).toEqual(['S0', 'S1', 'S2', 'S5']);
    expect(r).toMatchObject({ closed: 7, hidden: 6 });
    const all = shownSprintOptions(sprints(10), closed, new Set(['S5']), true);
    expect(values(all)).toHaveLength(10);
    expect(all).toMatchObject({ closed: 7, hidden: 0 });
  });

  it('nothing to toggle when no sprint is closed', () => {
    const r = shownSprintOptions(sprints(8), new Set(), new Set(), false);
    expect(values(r)).toHaveLength(8);
    expect(r).toMatchObject({ closed: 0, hidden: 0 });
  });
});

const standard = withKinds(standardFile.tasks as Task[]);
// standard.json has phases 0-2 and no sprints: read as the sprints Phase 0 (all done: closed), Phase 1, Phase 2
const model = sprintModel(standardFile.meta, standard, DEFAULT_VOCABULARY);
const ids = (tasks: Task[]) => tasks.map((t) => t.id);
const filters = (f: Partial<Record<keyof Filters, string[]>>): Filters => ({
  sprint: new Set(f.sprint),
  release: new Set(f.release),
  component: new Set(f.component),
  type: new Set(f.type),
  status: new Set(f.status),
  priority: new Set(f.priority),
  stage: new Set(f.stage),
  label: new Set(f.label),
  agent: new Set(f.agent),
});

/** filterOptions of the values `tasks` have, each by the page's filter rule (filterValues), as atm's tally offers them
 * (ATM-1221): what each case below says of the values in use */
function optionsOf(
  tasks: Task[],
  vocab: Vocabulary = DEFAULT_VOCABULARY,
  sprints: SprintModel = NO_SPRINTS,
  components?: Component[],
) {
  const values = (group: FilterGroup) => [
    ...new Set(tasks.flatMap((t) => filterValues(group, t, vocab, sprints)).filter(Boolean)),
  ];
  const offered = Object.fromEntries(FILTER_GROUPS.map((g) => [g, values(g)])) as unknown as OfferedValues;
  return filterOptions(offered, vocab, sprints, components);
}

describe('filterOptions', () => {
  it("derives options in the vocabulary's order, with its labels", () => {
    const o = optionsOf(standard, undefined, model);
    expect(o.sprint.map((x) => x.label)).toEqual(['Phase 1', 'Phase 2', 'Phase 0']);
    expect(o.type.map((x) => x.value)).toEqual(['feature', 'bugfix', 'test', 'infra', 'docs', 'refactor', 'polish']);
    expect(o.type[1].label).toBe('Bugfix');
    expect(o.status).toEqual([
      { value: 'todo', label: 'To Do' },
      { value: 'in_progress', label: 'In Progress' },
      { value: 'in_review', label: 'In Review' }, // no task is in review: still offered
      { value: 'blocked', label: 'Blocked' },
      { value: 'done', label: 'Done' },
      { value: 'skipped', label: 'Skipped' },
    ]);
  });

  it('offers no type for a task without one (an inbox item, ATM-1172)', () => {
    const items = [{ id: 'u1', name: 'A note', status: 'created' }] as unknown as Task[];
    expect(optionsOf(items).type).toEqual([]);
    expect(optionsOf([...items, standard[0]]).type.map((x) => x.value)).toEqual([standard[0].type]);
  });

  it('offers every status of the vocabulary, also when all tasks have the same one', () => {
    const allDone = standard.map((t) => ({ ...t, status: 'done' }));
    expect(optionsOf(allDone).status.map((x) => x.value)).toEqual([
      'todo',
      'in_progress',
      'in_review',
      'blocked',
      'done',
      'skipped',
    ]);
  });

  it("uses a project's vocabulary: its order and labels, phase names; values it doesn't list come last", () => {
    const vocab = vocabulary({
      statuses: [
        { id: 'doing', label: 'Doing', kind: 'active' },
        { id: 'todo', label: 'Backlog', kind: 'todo' },
        { id: 'done', label: 'Shipped', kind: 'done' },
      ],
      types: [{ id: 'test', label: 'Tests' }],
      phaseNames: new Map([[1, 'Core']]),
    });
    const o = optionsOf(standard, vocab, sprintModel({}, standard, vocab));
    // Doing has no task but is the project's: listed. Statuses it doesn't list but tasks use come last
    expect(o.status.map((x) => x.label)).toEqual(['Doing', 'Backlog', 'Shipped', 'Blocked', 'In Progress', 'Skipped']);
    expect(o.type.slice(0, 3).map((x) => x.label)).toEqual(['Tests', 'Bugfix', 'Docs']);
    // A named phase reads as a sprint called after it
    expect(o.sprint.map((x) => x.label)).toEqual(['Core', 'Phase 2', 'Phase 0']);
  });

  it('lists sprints in their order (phases numerically, not as strings)', () => {
    const t = { name: 'x', type: 'feature', description: '', status: 'todo' };
    const tasks = [10, 2, 1].map((phase, i) => ({ ...t, id: `T-${i}`, phase })) as Task[];
    const m = sprintModel({}, tasks, DEFAULT_VOCABULARY);
    expect(optionsOf(tasks, undefined, m).sprint.map((x) => x.value)).toEqual(['Phase 1', 'Phase 2', 'Phase 10']);
  });

  it('puts unknown statuses last', () => {
    expect(optionsOf(edgeFile.tasks as Task[]).status.map((x) => x.value)).toEqual([
      'todo',
      'in_progress',
      'in_review',
      'blocked',
      'done',
      'skipped',
      'review',
    ]);
  });

  it('is empty for no tasks, except the statuses, which come from the vocabulary', () => {
    expect({ ...optionsOf([]), status: [] }).toEqual({
      sprint: [],
      release: [],
      component: [],
      type: [],
      status: [],
      priority: [],
      stage: [],
      label: [],
      agent: [],
    });
  });

  it('offers the priorities in the data, most urgent first; a missing or unknown priority is the default', () => {
    const tasks = [
      { ...standard[0], priority: 'P3' },
      { ...standard[1], priority: 'P0' },
      { ...standard[2], priority: 'urgent!' },
      standard[3],
    ];
    expect(optionsOf(tasks).priority).toEqual([
      { value: 'P0', label: 'P0 Critical' },
      { value: 'P2', label: 'P2 Medium' },
      { value: 'P3', label: 'P3 Low' },
    ]);
    const p2 = filterTasks(tasks, filters({ priority: ['P2'] }));
    expect(ids(p2)).toEqual([standard[2].id, standard[3].id]);
  });
});

describe('sprints, releases and components (SR-7.1)', () => {
  const file = sprintsFile as TasksFile;
  // With atm's releases on them (its own, else its sprint's: the fake's, views.ts)
  const tasks = withLinks(withKinds(file.tasks as Task[]), file.meta);
  const m = sprintModel(file.meta, tasks, DEFAULT_VOCABULARY);
  const withComponents = tasks.map((t, i) => (i < 2 ? { ...t, components: ['api', 'ui'] } : t));

  it('the Sprint group: the active sprint, the planned ones, the backlog, then the closed ones', () => {
    // Alan Turing (planned) has no task here: left out. The active one is ACTIVE: whichever sprint is active (T-323)
    expect(optionsOf(tasks, undefined, m).sprint).toEqual([
      { value: ACTIVE, label: 'Ada Lovelace', state: 'active' },
      { value: BACKLOG, label: 'Backlog' },
      { value: 'Foundations', label: 'Foundations', state: 'closed' },
    ]);
  });

  it('ACTIVE selects the active sprint, and nothing while none is active (T-323)', () => {
    expect(ids(filterTasks(tasks, filters({ sprint: [ACTIVE] }), undefined, m))).toEqual(['T-002', 'T-003', 'T-004']);
    const none = sprintModel(
      { ...file.meta, sprints: (file.meta!.sprints as Sprint[]).map((s) => ({ ...s, state: 'closed' as const })) },
      tasks,
      DEFAULT_VOCABULARY,
    );
    expect(sprintSelection(new Set([ACTIVE, BACKLOG]), none)).toEqual(new Set([BACKLOG]));
    expect(filterTasks(tasks, filters({ sprint: [ACTIVE] }), undefined, none)).toHaveLength(tasks.length);
    const selected = new Set([ACTIVE]);
    expect(sprintSelection(selected, m)).toBe(selected);
  });

  it('filters by sprint (a name in any case) and by the backlog', () => {
    expect(ids(filterTasks(tasks, filters({ sprint: ['Ada Lovelace'] }), undefined, m))).toEqual([
      'T-002',
      'T-003',
      'T-004',
    ]);
    expect(ids(filterTasks(tasks, filters({ sprint: [BACKLOG] }), undefined, m))).toEqual(['T-005']);
  });

  it("a task's release is its own, else its sprint's; tasks without one match only All", () => {
    expect(optionsOf(tasks, undefined, m).release.map((o) => o.value)).toEqual(['1.0', '1.1']);
    expect(ids(filterTasks(tasks, filters({ release: ['1.0'] }), undefined, m))).toEqual(['T-001', 'T-002', 'T-003']);
  });

  it('components: a task matches any of its components', () => {
    expect(optionsOf(withComponents, undefined, m).component.map((o) => o.value)).toEqual(['api', 'ui']);
    expect(ids(filterTasks(withComponents, filters({ component: ['ui'] }), undefined, m))).toEqual(['T-001', 'T-002']);
  });
});

describe('labels', () => {
  const withLabels = [
    { ...standard[0], labels: ['ux', 'spike-2'] },
    { ...standard[1], labels: ['ux'] },
    { ...standard[2], labels: ['api', 'ux', 7 as unknown as string] },
    standard[3],
  ];

  it('offers the labels in the data, alphabetically; meta.labels sets their text and order first', () => {
    expect(optionsOf(withLabels).label).toEqual([
      { value: 'api', label: 'api' },
      { value: 'spike-2', label: 'spike-2' },
      { value: 'ux', label: 'ux' },
    ]);
    const vocab = vocabulary({
      labels: [
        { id: 'ux', label: 'UX' },
        { id: 'nope', label: 'nope' },
      ],
    });
    expect(optionsOf(withLabels, vocab).label.map((o) => o.label)).toEqual(['UX', 'api', 'spike-2']);
  });

  it('a task matches when it has any selected label; tasks without labels match only "All"', () => {
    expect(ids(filterTasks(withLabels, filters({ label: ['spike-2', 'api'] })))).toEqual([
      standard[0].id,
      standard[2].id,
    ]);
    expect(filterTasks(withLabels, filters({}))).toHaveLength(4);
  });
});

describe('the stage group', () => {
  it('offers the stages done tasks have, in order; filters by them; tasks not done have none', () => {
    const done = standardFile.tasks.filter((t) => t.status === 'done') as Task[];
    // Each with the stage atm gives it (the fake's, views.ts)
    const tasks = withKinds([
      { ...done[0], merged_at: '2026-04-01T00:00:00Z', pr: { number: 2 } },
      { ...done[1], pr: { number: 3, url: 'u' } },
      done[2],
      { ...(standardFile.tasks.find((t) => t.status === 'todo') as Task), pr: { number: 3 } },
    ]);
    expect(optionsOf(tasks).stage).toEqual([
      { value: 'done', label: 'Done' },
      { value: 'in_pr', label: 'In PR' },
      { value: 'merged', label: 'Merged' },
    ]);
    expect(ids(filterTasks(tasks, filters({ stage: ['in_pr'] })))).toEqual([done[1].id]);
  });
});

describe('the agent group', () => {
  const started = [
    { ...standard[0], started_by: 'claude:aaaa' },
    { ...standard[1], agent: 'claude:bbbb' },
    { ...standard[2], started_by: 'alice@host:/repo' },
    standard[3],
  ];

  it('offers who started tasks (an older agent field too), shortened; filters by it', () => {
    expect(optionsOf(started).agent).toEqual([
      { value: 'alice@host:/repo', label: 'alice@host' },
      { value: 'claude:aaaa', label: 'claude:aaaa' },
      { value: 'claude:bbbb', label: 'claude:bbbb' },
    ]);
    expect(ids(filterTasks(started, filters({ agent: ['claude:bbbb'] })))).toEqual([standard[1].id]);
  });
});

describe('filterTasks', () => {
  it('returns everything with no filters', () => {
    expect(filterTasks(standard, emptyFilters())).toHaveLength(12);
  });

  it('ORs values within a group', () => {
    expect(filterTasks(standard, filters({ sprint: ['Phase 1', 'Phase 2'] }), undefined, model)).toHaveLength(8);
  });

  it('ANDs across groups', () => {
    const f = filters({ sprint: ['Phase 1', 'Phase 2'], type: ['test'] });
    expect(ids(filterTasks(standard, f, undefined, model))).toEqual(['T-009']);
    expect(ids(filterTasks(standard, filters({ type: ['feature'], status: ['done'] })))).toEqual(['T-004']);
  });

  it('can match nothing', () => {
    expect(filterTasks(standard, filters({ status: ['blocked'], type: ['docs'] }))).toEqual([]);
  });

  it('keeps file order', () => {
    expect(ids(filterTasks(standard, filters({ status: ['done'] })))).toEqual([
      'T-001',
      'T-002',
      'T-003',
      'T-004',
      'T-012',
    ]);
  });
});

describe('toggleFilter / isActive', () => {
  it('toggles values without mutating the input', () => {
    const start = emptyFilters();
    const one = toggleFilter(start, 'type', 'test');
    expect(start.type.size).toBe(0);
    expect([...one.type]).toEqual(['test']);
    expect(toggleFilter(one, 'type', 'test').type.size).toBe(0);
  });

  it('"all" clears only its group', () => {
    const f = toggleFilter(toggleFilter(emptyFilters(), 'sprint', 'Phase 1'), 'type', 'test');
    const cleared = toggleFilter(f, 'sprint', 'all');
    expect(cleared.sprint.size).toBe(0);
    expect([...cleared.type]).toEqual(['test']);
  });

  it('"all" is active exactly when the group is empty', () => {
    const f = toggleFilter(emptyFilters(), 'status', 'done');
    expect(isActive(f, 'status', 'all')).toBe(false);
    expect(isActive(f, 'status', 'done')).toBe(true);
    expect(isActive(f, 'sprint', 'all')).toBe(true);
  });
});
