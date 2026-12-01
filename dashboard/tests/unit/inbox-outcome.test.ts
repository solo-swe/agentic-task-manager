import { describe, expect, it } from 'vitest';
import type { InboxItem, TaskState } from '../../src/lib/api/inbox';
import {
  filterCounts,
  filterOf,
  INBOX_FILTERS,
  isInboxFilter,
  itemsUnder,
  outcomeOf,
} from '../../src/lib/inbox-outcome';

// What became of an inbox item (lib/inbox-outcome.ts, ATM-798, inbox IN-16): an injected item by its tasks' states

const t = (kind: string | null, more: Partial<TaskState> = {}): TaskState => ({
  key: `T-${Math.random()}`,
  found: true,
  status: kind ?? 'odd',
  kind,
  ...more,
});
const missing: TaskState = { key: 'T-0', found: false };

describe('outcomeOf', () => {
  it.each([
    ['one task, in no sprint', [t('todo')], 'tasks'],
    ['every task in no sprint', [t('todo'), t('todo')], 'tasks'],
    ['one in a sprint, none started', [t('todo', { sprint: 'S1' })], 'planned'],
    ['one in a sprint, another not', [t('todo'), t('todo', { sprint: 'S1' })], 'planned'],
    ['one at work', [t('active', { sprint: 'S1' })], 'progress'],
    ['one in review', [t('review')], 'progress'],
    ['one blocked', [t('blocked')], 'progress'],
    ['one done, another to do', [t('done', { sprint: 'S1' }), t('todo')], 'progress'],
    ['every task done', [t('done'), t('done', { sprint: 'S1' })], 'closed'],
    ['done and skipped', [t('done'), t('skipped')], 'closed'],
    ['every task skipped', [t('skipped')], 'closed'],
    // A skipped one is no work started: the others say
    ['one skipped, another to do', [t('skipped'), t('todo')], 'tasks'],
    ['one skipped, another planned', [t('skipped'), t('todo', { sprint: 'S1' })], 'planned'],
    // Archived tasks: atm gives them done (or skipped)
    ['an archived one done', [t('done', { archived: true })], 'closed'],
    ['an archived one done, another at work', [t('done', { archived: true }), t('active')], 'progress'],
    // A task atm can't find says nothing
    ['one missing, another planned', [missing, t('todo', { sprint: 'S1' })], 'planned'],
    ['one missing, another done', [missing, t('done')], 'closed'],
    ['every task missing', [missing], 'tasks'],
    ['no states at all', [], 'tasks'],
    // A status of no known kind is work not started
    ['a status of no kind', [t(null)], 'tasks'],
    ['a status of no kind, in a sprint', [t(null, { sprint: 'S1' })], 'planned'],
    // Another project's task has no sprint: started or not, by its kind
    ['another project’s to do', [t('todo', { project: 'LFB' })], 'tasks'],
    ['another project’s at work', [t('active', { project: 'LFB' })], 'progress'],
  ] as const)('%s → %s', (_, states, outcome) => {
    expect(outcomeOf(states)).toBe(outcome);
  });
});

const item = (id: string, state: InboxItem['state'], task_states?: TaskState[]): InboxItem => ({
  id,
  text: id,
  state,
  ...(task_states ? { tasks: task_states.map((s) => s.key), task_states } : {}),
});

describe('the filters', () => {
  const items = [
    item('IN-7', 'created'),
    item('IN-6', 'injected', [t('todo')]),
    item('IN-5', 'injected', [t('todo', { sprint: 'S1' })]),
    item('IN-4', 'injected', [t('active')]),
    item('IN-3', 'injected', [t('done')]),
    item('IN-2', 'discarded'),
    // Injected, its states not given: tasks created
    item('IN-1', 'injected'),
  ];

  it('an item is under one filter: open, discarded, or what became of its tasks', () => {
    expect(items.map(filterOf)).toEqual(['created', 'tasks', 'planned', 'progress', 'closed', 'discarded', 'tasks']);
  });

  it('each filter lists its items in their order; All every one', () => {
    expect(itemsUnder(items, 'tasks').map((i) => i.id)).toEqual(['IN-6', 'IN-1']);
    expect(itemsUnder(items, 'closed').map((i) => i.id)).toEqual(['IN-3']);
    expect(itemsUnder(items, 'all')).toEqual(items);
    expect(itemsUnder([], 'created')).toEqual([]);
  });

  it('counts each filter, All every item; none, each nought', () => {
    expect(filterCounts(items)).toEqual({
      waiting: 0,
      created: 1,
      tasks: 2,
      planned: 1,
      progress: 1,
      closed: 1,
      discarded: 1,
      all: 7,
    });
    expect(Object.values(filterCounts([]))).toEqual(INBOX_FILTERS.map(() => 0));
  });

  it('knows its filters by name, and no other', () => {
    expect(INBOX_FILTERS.map((f) => f.filter).every(isInboxFilter)).toBe(true);
    expect(['injected', 'open', '', 'ALL'].some(isInboxFilter)).toBe(false);
  });
});
