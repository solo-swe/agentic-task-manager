import { describe, expect, it } from 'vitest';
import { ACTIVE, BACKLOG, emptyFilters, type Filters } from '../../src/lib/filters';
import { NO_SPRINTS, type SprintModel } from '../../src/lib/sprints';
import { groupQuery, kanbanQuery, listQuery, pageQuery, questionQuery } from '../../src/lib/tasks/list-query';

const withSprints = {
  ...NO_SPRINTS,
  sprints: [
    { id: 'S1', state: 'active' },
    { id: 'S0', state: 'closed' },
  ],
} as unknown as SprintModel;
const filters = (f: Partial<Record<keyof Filters, string[]>>): Filters => {
  const all = emptyFilters();
  for (const [group, values] of Object.entries(f)) all[group as keyof Filters] = new Set(values);
  return all;
};
const ask = (f: Filters, model = NO_SPRINTS, search = '', sort: 'file' | 'priority' = 'file') =>
  listQuery({ filters: f, model, search, sort }).toString();

describe('listQuery', () => {
  it('names each group’s values, the search and the sort as atm takes them; nothing for no filters', () => {
    expect(ask(emptyFilters())).toBe('');
    expect(ask(filters({ label: ['ui', 'api'], status: ['todo'], stage: ['merged'] }))).toBe(
      'status=todo&stage=merged&label=ui&label=api',
    );
    expect(ask(emptyFilters(), NO_SPRINTS, '  config*  ', 'priority')).toBe('search=config*&sort=priority');
  });

  it('the inbox’s items are asked in their collection; the tasks’ name none (ATM-1240)', () => {
    const asked = (collection?: 'tasks' | 'inbox') =>
      listQuery({ filters: emptyFilters(), model: NO_SPRINTS, search: 'x', sort: 'file', collection }).toString();
    expect(asked('inbox')).toBe('collection=inbox&search=x');
    expect(asked('tasks')).toBe('search=x');
    expect(asked()).toBe('search=x');
  });

  it('a key or UUID typed whole asks for the task it names (atm resolves it) instead of searching', () => {
    const asked = (search: string, meta?: { key?: string; key_history?: string[] }) =>
      listQuery({ filters: emptyFilters(), model: NO_SPRINTS, search, meta, sort: 'file' }).toString();
    const meta = { key: 'ATM', key_history: ['OLD'] };
    expect(asked(' atm-12 ', meta)).toBe('only=atm-12');
    expect(asked('OLD-3', meta)).toBe('only=OLD-3');
    expect(asked('0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b', meta)).toBe('only=0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b');
    expect(asked('T-002')).toBe('only=T-002');
    expect(asked('SDB-12', meta)).toBe('search=SDB-12');
    expect(asked('parser', meta)).toBe('search=parser');
  });

  it('the Sprint filter’s own values: the active sprint by its ID, the backlog as backlog; the active one with none active is none', () => {
    expect(ask(filters({ sprint: [ACTIVE, BACKLOG, 'S0'] }), withSprints)).toBe('sprint=S1&backlog=true&sprint=S0');
    expect(ask(filters({ sprint: [ACTIVE] }), NO_SPRINTS)).toBe('');
  });
});

describe('kanbanQuery (ATM-1352)', () => {
  it('the Sprint filter’s values as the address writes them, which atm resolves; the others and the search as the List asks', () => {
    const asked = kanbanQuery({ filters: filters({ sprint: [ACTIVE, BACKLOG], label: ['ui'] }), search: ' parser ' });
    expect(asked.toString()).toBe('sprint=%3Aactive&sprint=%3Abacklog&label=ui&search=parser');
  });

  it('a saved view’s lists are taken as the filters’ sets are, and a key typed whole is the task it names', () => {
    const saved = { ...Object.fromEntries(Object.keys(emptyFilters()).map((g) => [g, []])), status: ['todo'] };
    const asked = kanbanQuery({ filters: saved as never, search: 'ATM-3', meta: { key: 'ATM' } });
    expect(asked.toString()).toBe('status=todo&only=ATM-3');
  });
});

describe('groupQuery and pageQuery', () => {
  const base = new URLSearchParams('sprint=S1&backlog=true&label=ui&status=todo');

  it('a group’s own value replaces the filter’s for its group; ungrouped, the query as it is', () => {
    expect(groupQuery(base, { by: 'none', key: 'all' }).toString()).toBe(base.toString());
    expect(groupQuery(base, { by: 'sprint', key: 'S0' }).toString()).toBe('label=ui&status=todo&sprint=S0');
    expect(groupQuery(base, { by: 'sprint', key: BACKLOG }).toString()).toBe('label=ui&status=todo&backlog=true');
    expect(groupQuery(base, { by: 'label', key: ':none' }).toString()).toBe(
      'sprint=S1&backlog=true&status=todo&label=%3Anone',
    );
    expect(groupQuery(base, { by: 'component', key: 'app' }).get('component')).toBe('app');
  });

  it('a page: from an offset, its size, of the archive when asked', () => {
    expect(pageQuery(new URLSearchParams('sort=priority'), 50, false)).toBe('sort=priority&offset=50&limit=50');
    expect(pageQuery(new URLSearchParams(), 0, true, 10)).toBe('offset=0&limit=10&archived=true');
  });

  it('the items waiting on you: the query with a question for you, the query itself unchanged', () => {
    const query = new URLSearchParams('collection=inbox&status=created');
    expect(questionQuery(query).toString()).toBe('collection=inbox&status=created&question_for_you=true');
    expect(query.toString()).toBe('collection=inbox&status=created');
  });
});
