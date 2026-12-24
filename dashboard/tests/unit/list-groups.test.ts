import { describe, expect, it } from 'vitest';
import { BACKLOG } from '../../src/lib/filters';
import type { FilterFacets, TaskTallies } from '$generated/api';
import { NO_VALUE, pagedGroups, severalSprints, shownFacets } from '../../src/lib/list-groups';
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

describe('pagedGroups’ order (T-323)', () => {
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
    const f = facets({ sprint: facet({ Old: 1, Later: 1, Newer: 1, Next: 1, Now: 1 }, 1) });
    expect(pagedGroups([f], 'sprint', new Set(), more, vocab).map((g) => g.key)).toEqual([
      'Now',
      'Next',
      'Later',
      BACKLOG,
      'Newer',
      'Old',
    ]);
  });

  it("by label: meta.labels' text and order first; those with none last", () => {
    const v = vocabulary({ labels: [{ id: 'ux', label: 'UX' }] });
    const f = facets({ label: facet({ api: 2, ux: 1 }, 1) });
    expect(groupsOf(pagedGroups([f], 'label', new Set(), model, v))).toEqual([
      ['ux', 'UX', 1],
      ['api', 'api', 2],
      [NO_VALUE, 'No label', 1],
    ]);
  });
});
