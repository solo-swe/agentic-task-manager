import { describe, expect, it } from 'vitest';
import { BACKLOG } from '../../src/lib/filters';
import type { FilterFacets, TaskTallies } from '$generated/api';
import { groupList, NO_VALUE, pagedGroups, severalSprints, shownFacets } from '../../src/lib/list-groups';
import type { Task, TasksFile } from '../../src/lib/types';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';
import { sprintModel, vocabulary, withKinds } from './views';
import sprintsFile from '../fixtures/sprints.json';

// fixtures/sprints.json: Foundations closed (T-001), Ada Lovelace active (T-002–T-004), Alan Turing planned (none),
// T-005 in the backlog
const file = sprintsFile as TasksFile;
const tasks = withKinds(file.tasks as Task[]);
const vocab = DEFAULT_VOCABULARY;
const model = sprintModel(file.meta, tasks, vocab);
const shape = (groups: ReturnType<typeof groupList>) => groups.map((g) => [g.key, g.tasks.map((t) => t.id)]);

/** A facet of `values` (value → tasks) and `none`, among `tasks` */
const facet = (values: Record<string, number>, none = 0, tasks = 0) => ({
  tasks,
  values: Object.entries(values).map(([value, n]) => ({ value, tasks: n })),
  none,
});
const facets = (f: Partial<FilterFacets>): FilterFacets => ({
  matching: 0,
  sprint: facet({}),
  release: facet({}),
  component: facet({}),
  type: facet({}),
  status: facet({}),
  priority: facet({}),
  stage: facet({}),
  label: facet({}),
  agent: facet({}),
  ...f,
});
const groupsOf = (groups: ReturnType<typeof pagedGroups>) => groups.map((g) => [g.key, g.label, g.count]);

describe('pagedGroups (ATM-1235)', () => {
  it('by sprint: the active, the planned, the backlog, the closed; only those holding tasks, the archive’s added', () => {
    const working = facets({ sprint: facet({ Foundations: 2, 'Ada Lovelace': 3 }, 1) });
    const archived = facets({ sprint: facet({ Foundations: 4 }) });
    expect(groupsOf(pagedGroups([working, archived], 'sprint', new Set(), model, vocab))).toEqual([
      ['Ada Lovelace', 'Ada Lovelace', 3],
      [BACKLOG, 'Backlog', 1],
      ['Foundations', 'Foundations', 6],
    ]);
    expect(pagedGroups([working], 'sprint', new Set(), model, vocab)[0].sprint?.state).toBe('active');
    // A group the filters narrow lists only the values selected
    expect(groupsOf(pagedGroups([working], 'sprint', new Set([BACKLOG]), model, vocab))).toEqual([
      [BACKLOG, 'Backlog', 1],
    ]);
  });

  it('by label or component: in their order, the tasks with none last; ungrouped, every task the filters keep', () => {
    const f = facets({ matching: 7, label: facet({ ux: 2, api: 3 }, 2), component: facet({ app: 1 }, 6) });
    expect(groupsOf(pagedGroups([f], 'label', new Set(), model, vocab))).toEqual([
      ['api', 'api', 3],
      ['ux', 'ux', 2],
      [NO_VALUE, 'No label', 2],
    ]);
    expect(groupsOf(pagedGroups([f], 'component', new Set(['app']), model, vocab))).toEqual([['app', 'app', 1]]);
    expect(groupsOf(pagedGroups([f], 'component', new Set(), model, vocab)).at(-1)).toEqual([
      NO_VALUE,
      'No component',
      6,
    ]);
    expect(groupsOf(pagedGroups([f, facets({ matching: 2 })], 'none', new Set(), model, vocab))).toEqual([
      ['all', 'All', 9],
    ]);
    expect(pagedGroups([], 'label', new Set(), model, vocab)).toEqual([]);
  });
});

describe('shownFacets and severalSprints', () => {
  it('the working tasks’ facets, the archive’s too with it; several sprints when the kept tasks are in two or more', () => {
    const working = facets({ sprint: facet({ S1: 2 }) });
    const archived = facets({ sprint: facet({ S1: 1 }, 1) });
    const tally = { working: { facets: working }, archived: { facets: archived } } as unknown as TaskTallies;
    expect(shownFacets(tally, false)).toEqual([working]);
    expect(shownFacets(tally, true)).toEqual([working, archived]);
    expect(shownFacets(null, true)).toEqual([]);
    // S1 in both lists is one sprint; the archive's backlog makes two
    expect(severalSprints([working])).toBe(false);
    expect(severalSprints([working, facets({ sprint: facet({ S1: 1 }) })])).toBe(false);
    expect(severalSprints([working, archived])).toBe(true);
  });
});

describe('groupList (T-323)', () => {
  it('by sprint: the active one, the planned ones in order, the backlog, then the closed ones, most recent first', () => {
    const more = sprintModel(
      {
        sprints: [
          { id: 'Old', state: 'closed' },
          { id: 'Newer', state: 'closed' },
          { id: 'Now', state: 'active' },
          { id: 'Next', state: 'planned' },
          { id: 'Later', state: 'planned' },
        ],
      },
      [],
      vocab,
    );
    const at = (sprint: string | undefined, id: string) => ({ id, sprint, status: 'todo', type: 'feature' }) as Task;
    const list = [at('Old', 'T-1'), at('Later', 'T-2'), at(undefined, 'T-3'), at('Newer', 'T-4'), at('Next', 'T-5')];
    list.push(at('Now', 'T-6'));
    expect(shape(groupList(list, 'sprint', more, vocab))).toEqual([
      ['Now', ['T-6']],
      ['Next', ['T-5']],
      ['Later', ['T-2']],
      [BACKLOG, ['T-3']],
      ['Newer', ['T-4']],
      ['Old', ['T-1']],
    ]);
  });

  it('by sprint: only sprints with tasks shown; each group has its sprint, the backlog none', () => {
    const groups = groupList(tasks, 'sprint', model, vocab);
    expect(shape(groups)).toEqual([
      ['Ada Lovelace', ['T-002', 'T-003', 'T-004']],
      [BACKLOG, ['T-005']],
      ['Foundations', ['T-001']],
    ]);
    expect(groups[0]).toMatchObject({ label: 'Ada Lovelace', sprint: { state: 'active' } });
    expect(groups[1]).toMatchObject({ label: 'Backlog' });
    expect(groups[1].sprint).toBeUndefined();
  });

  it("by label: meta.labels' text and order; a task with several is in each; those with none last", () => {
    const labeled = [{ ...tasks[0], labels: ['ux', 'api'] }, { ...tasks[1], labels: ['api'] }, tasks[2]];
    const v = vocabulary({ labels: [{ id: 'ux', label: 'UX' }] });
    const groups = groupList(labeled, 'label', model, v);
    expect(shape(groups)).toEqual([
      ['ux', ['T-001']],
      ['api', ['T-001', 'T-002']],
      ['', ['T-003']],
    ]);
    expect(groups.map((g) => g.label)).toEqual(['UX', 'api', 'No label']);
  });

  it('by component: alphabetically, those with none last; none: one group', () => {
    const parts = [{ ...tasks[0], components: ['ui', 'api'] }, tasks[1]];
    expect(shape(groupList(parts, 'component', model, vocab))).toEqual([
      ['api', ['T-001']],
      ['ui', ['T-001']],
      ['', ['T-002']],
    ]);
    expect(groupList(parts, 'component', model, vocab).at(-1)?.label).toBe('No component');
    expect(shape(groupList(parts, 'none', model, vocab))).toEqual([['all', ['T-001', 'T-002']]]);
  });
});
