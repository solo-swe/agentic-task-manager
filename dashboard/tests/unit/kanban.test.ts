// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { BACKLOG } from '../../src/lib/filters';
import {
  boardColumns,
  columnCards,
  columnKey,
  columnOrder,
  columnQuery,
  OTHER_COLUMN,
  readiness,
  seededColumns,
} from '../../src/lib/kanban';
import type { Task } from '../../src/lib/types';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';
import { derived, vocabulary } from './views';

const t = (id: string, status: string, extra: Partial<Task> = {}): Task => ({
  id,
  name: id,
  phase: 0,
  type: 'feature',
  description: '',
  status,
  dependencies: [],
  ...extra,
});

describe('the paged board (ATM-1236)', () => {
  const opts = (o: Partial<Parameters<typeof boardColumns>[2]> = {}) => ({
    showSkipped: false,
    statusFilter: new Set<string>(),
    vocab: DEFAULT_VOCABULARY,
    ...o,
  });
  const ids = (columns: ReturnType<typeof boardColumns>) => columns.map((c) => c.id);

  it('its columns: the vocabulary’s, skipped behind its toggle or the filter, Review off only while a task is in it, Other for the unknown kept', () => {
    expect(ids(boardColumns(new Set(), new Set(), opts()))).toEqual([
      'todo',
      'in_progress',
      'in_review',
      'blocked',
      'done',
    ]);
    expect(ids(boardColumns(new Set(), new Set(), opts({ showSkipped: true }))).at(-1)).toBe('skipped');
    expect(ids(boardColumns(new Set(), new Set(), opts({ statusFilter: new Set(['skipped']) }))).at(-1)).toBe(
      'skipped',
    );
    expect(ids(boardColumns(new Set(), new Set(), opts({ reviews: false })))).not.toContain('in_review');
    expect(ids(boardColumns(new Set(['in_review']), new Set(), opts({ reviews: false })))).toContain('in_review');
    expect(ids(boardColumns(new Set(), new Set(['odd']), opts({ statusFilter: new Set(['todo']) })))).not.toContain(
      OTHER_COLUMN,
    );
    const other = boardColumns(new Set(), new Set(['todo', 'odd', 'weird']), opts()).at(-1)!;
    expect([other.id, other.label, other.kind, other.statuses]).toEqual([
      OTHER_COLUMN,
      'Other',
      undefined,
      ['odd', 'weird'],
    ]);
  });

  it('a custom vocabulary’s columns, in its order and with its labels; skipped-kind columns behind the toggle', () => {
    const vocab = vocabulary({
      statuses: [
        { id: 'backlog', label: 'Backlog', kind: 'todo' },
        { id: 'doing', label: 'Doing', kind: 'active' },
        { id: 'awaiting_user', label: 'Awaiting you', kind: 'review' },
        { id: 'shipped', label: 'Shipped', kind: 'done' },
        { id: 'dropped', label: 'Dropped', kind: 'skipped' },
      ],
    });
    expect(boardColumns(new Set(), new Set(['todo']), opts({ vocab })).map((c) => [c.id, c.label, c.kind])).toEqual([
      ['backlog', 'Backlog', 'todo'],
      ['doing', 'Doing', 'active'],
      ['awaiting_user', 'Awaiting you', 'review'],
      ['shipped', 'Shipped', 'done'],
      [OTHER_COLUMN, 'Other', undefined],
    ]);
    expect(ids(boardColumns(new Set(), new Set(), opts({ vocab, showSkipped: true })))).toContain('dropped');
  });

  it('each column’s order and query: its statuses in place of the filter’s, a lane’s sprint, none when the filter empties it', () => {
    expect(['todo', 'active', 'done', 'review', undefined].map((k) => columnOrder(k as never))).toEqual([
      'ready_first',
      'recently_started',
      'recently_completed',
      'phase',
      'phase',
    ]);
    const [todo, , , , done] = boardColumns(new Set(), new Set(), opts());
    const base = new URLSearchParams('label=ui&sort=priority&sprint=S1');
    expect(columnQuery(base, todo)!.toString()).toBe('label=ui&sort=ready_first&sprint=S1&status=todo&fields=card');
    expect(columnQuery(base, done, BACKLOG)!.toString()).toBe(
      'label=ui&sort=recently_completed&status=done&fields=card&backlog=true',
    );
    expect(columnQuery(base, done, 'S2')!.get('sprint')).toBe('S2');
    const filtered = new URLSearchParams('status=done');
    expect(columnQuery(filtered, todo)).toBeNull();
    expect(columnQuery(filtered, done)!.getAll('status')).toEqual(['done']);
  });

  it('a column’s cards in atm’s order: a to-do task’s readiness, the one atm takes next marked', () => {
    const tasks = [
      { id: 'T-2', name: 'b', type: 'feature', status: 'todo', derived: derived({ kind: 'todo', ready: false }) },
      { id: 'T-1', name: 'a', type: 'feature', status: 'todo', derived: derived({ kind: 'todo', ready: true }) },
    ] as Task[];
    const cards = columnCards(tasks, 'todo', 'T-1');
    expect(cards.map((c) => [c.task.id, c.readiness?.ready, c.nextUp])).toEqual([
      ['T-2', false, false],
      ['T-1', true, true],
    ]);
    expect(columnCards(tasks, 'done', null)[0].readiness).toBeUndefined();
    expect(columnCards(tasks, 'review', 'T-2').map((c) => c.nextUp)).toEqual([true, false]);
    expect(columnCards(tasks, 'todo', null).some((c) => c.nextUp)).toBe(false);
  });
});

describe('the kanban route’s columns seeded (ATM-1352)', () => {
  const page = (total: number) => ({
    tasks: [],
    total,
    kinds: { todo: 0, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 },
  });

  it('each column under the board’s key with its own query; the statuses no status names under the Other column', () => {
    const query = new URLSearchParams('sprint=S1');
    const seeded = seededColumns(
      [
        { statuses: ['todo'], page: page(2) },
        { statuses: ['done'], page: page(5) },
        { statuses: ['odd', 'nonsense'], page: page(1) },
      ],
      DEFAULT_VOCABULARY,
      query,
    );
    expect([...seeded.keys()]).toEqual([
      columnKey({ id: 'todo' }),
      columnKey({ id: 'done' }),
      columnKey({ id: OTHER_COLUMN }),
    ]);
    expect(seeded.get('board::todo')!.query.toString()).toBe('sprint=S1&status=todo&sort=ready_first&fields=card');
    expect(seeded.get('board::done')!.answer.total).toBe(5);
    expect(seeded.get(columnKey({ id: OTHER_COLUMN }))!.query.getAll('status')).toEqual(['odd', 'nonsense']);
  });

  it('a column the status filter leaves empty is left out, and a lane is part of the key', () => {
    const seeded = seededColumns(
      [{ statuses: ['todo'], page: page(2) }],
      DEFAULT_VOCABULARY,
      new URLSearchParams('status=done'),
    );
    expect(seeded.size).toBe(0);
    expect(columnKey({ id: 'todo' }, 'S2')).toBe('board:S2:todo');
  });
});

describe('readiness: atm’s word, for every task (T-366, T-387)', () => {
  const said = derived({ kind: 'todo', ready: true, priority: 'P2' });

  it('ready as atm says it: an archived dependency it can’t see is done', () => {
    expect(readiness(t('x', 'todo', { dependencies: ['gone'], derived: said }))).toEqual({ ready: true });
  });

  it('waiting on the dependencies atm names', () => {
    const waiting = { ...said, ready: false, waiting_for: ['b'] };
    expect(readiness(t('x', 'todo', { dependencies: ['a', 'b'], derived: waiting }))).toEqual({
      ready: false,
      waitingOn: ['b'],
    });
  });

  it('a task without atm’s values is never called ready: the dashboard doesn’t judge it itself', () => {
    expect(readiness(t('x', 'todo', { dependencies: [] }))).toEqual({ ready: false, waitingOn: [] });
    expect(readiness(t('x', 'todo', { derived: {} as Task['derived'] }))).toEqual({ ready: false, waitingOn: [] });
  });
});
