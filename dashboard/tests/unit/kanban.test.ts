// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { BACKLOG } from '../../src/lib/filters';
import {
  boardColumns,
  buildBoard,
  buildLanes,
  columnCards,
  columnOrder,
  columnQuery,
  OTHER_COLUMN,
  readiness,
} from '../../src/lib/kanban';
import type { Task, TasksFile } from '../../src/lib/types';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';
import { derived, sprintModel, vocabulary, withKinds } from './views';
import sprintsData from '../fixtures/sprints.json';
import standard from '../fixtures/standard.json';

const sprintsFixture = sprintsData as TasksFile;

// The board and lanes of tasks as atm serves them: each with its kind in the board's vocabulary
type Options = Parameters<typeof buildBoard>[2];
const boardOf = (tasks: Task[], allTasks: Task[], options: Options) =>
  buildBoard(withKinds(tasks, options.vocab), withKinds(allTasks, options.vocab), options);
const lanesOf = (tasks: Task[], allTasks: Task[], options: Parameters<typeof buildLanes>[2]) =>
  buildLanes(withKinds(tasks, options.vocab), withKinds(allTasks, options.vocab), options);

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
const ids = (tasks: { task: Task }[]) => tasks.map((c) => c.task.id);
const all = { showSkipped: false, statusFilter: new Set<string>() };
/** A to-do task's derived values as atm gives them: ready, or waiting for these */
const said = (...waitingFor: string[]): Task['derived'] =>
  derived({ kind: 'todo', ready: !waitingFor.length, waiting_for: waitingFor, priority: 'P2' });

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
    // Only the unknown statuses a status filter names, when one is on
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
    expect(columnQuery(base, todo)!.toString()).toBe('label=ui&sort=ready_first&sprint=S1&status=todo');
    expect(columnQuery(base, done, BACKLOG)!.toString()).toBe(
      'label=ui&sort=recently_completed&status=done&backlog=true',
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

describe('Next up: atm says which task it is (T-321)', () => {
  const tasks = [t('T-1', 'todo'), t('T-2', 'todo'), t('T-3', 'in_review', { review_state: 'changes_requested' })];
  const marked = (nextUp: string | null | undefined) =>
    boardOf(tasks, tasks, { ...all, nextUp })
      .flatMap((c) => c.cards)
      .filter((c) => c.nextUp)
      .map((c) => c.task.id);

  it("marks the task the project summary's next names, whichever column it is in", () => {
    expect(marked('T-2')).toEqual(['T-2']);
    // A task back from review, which atm next hands out first
    expect(marked('T-3')).toEqual(['T-3']);
  });

  it('marks nothing without one (nothing ready, or a summary without next)', () => {
    expect(marked(null)).toEqual([]);
    expect(marked(undefined)).toEqual([]);
  });
});

describe('buildBoard', () => {
  it("has the vocabulary's columns by default (Skipped hidden), with counts", () => {
    const board = boardOf(standard.tasks as Task[], standard.tasks as Task[], all);
    expect(board.map((c) => [c.label, c.cards.length])).toEqual([
      ['To Do', 4],
      ['In Progress', 1],
      ['In Review', 0],
      ['Blocked', 1],
      ['Done', 5],
    ]);
  });

  it('shows Skipped on request and Other only for unknown statuses', () => {
    const tasks = [t('a', 'skipped'), t('b', 'review'), t('c', 'todo')];
    expect(boardOf(tasks, tasks, all).map((c) => c.id)).toEqual([
      'todo',
      'in_progress',
      'in_review',
      'blocked',
      'done',
      'other',
    ]);
    expect(boardOf(tasks, tasks, { ...all, showSkipped: true }).map((c) => c.id)).toContain('skipped');
    expect(boardOf([tasks[2]], tasks, all).map((c) => c.id)).not.toContain('other');
  });

  // ATM-1119: Review off hides the review lane, never a task in it
  it('with Review off: no In Review column, unless a task (filtered out or not) is in review', () => {
    const tasks = standard.tasks as Task[];
    const off = { ...all, reviews: false };
    expect(boardOf(tasks, tasks, off).map((c) => c.id)).toEqual(['todo', 'in_progress', 'blocked', 'done']);
    const inReview = [...tasks, t('r', 'in_review')];
    expect(boardOf(inReview, inReview, off).map((c) => c.id)).toContain('in_review');
    // Filtered out of the board, it still keeps the column, as a status filter does
    expect(boardOf(tasks, inReview, off).map((c) => c.id)).toContain('in_review');
    expect(boardOf(tasks, tasks, all).map((c) => c.id)).toContain('in_review');
  });

  it('keeps every column under a status filter, adding Skipped when the filter names it', () => {
    const tasks = standard.tasks as Task[];
    const done = tasks.filter((x) => x.status === 'done');
    const board = boardOf(done, tasks, { ...all, statusFilter: new Set(['done', 'skipped']) });
    expect(board.map((c) => c.id)).toEqual(['todo', 'in_progress', 'in_review', 'blocked', 'done', 'skipped']);
    expect(board.find((c) => c.id === 'in_review')!.cards).toEqual([]);
    expect(boardOf(done, tasks, { ...all, statusFilter: new Set(['done']) }).map((c) => c.id)).not.toContain('skipped');
  });

  it('orders Todo ready-first, then by priority and ID', () => {
    const tasks = [
      t('T-1', 'todo', { dependencies: ['T-9'], derived: said('T-9') }),
      t('T-3', 'todo', { derived: said() }),
      t('T-2', 'todo', { derived: said() }),
      // atm's priority is the one that counts (ATM-680)
      t('T-4', 'todo', { priority: 'P0', derived: { ...said()!, priority: 'P0' } }),
      t('T-9', 'in_progress'),
    ];
    const todo = boardOf(tasks, tasks, all)[0];
    expect(ids(todo.cards)).toEqual(['T-4', 'T-2', 'T-3', 'T-1']);
    expect(todo.cards.map((c) => c.readiness?.ready)).toEqual([true, true, true, false]);
  });

  it('orders In Progress by start and Done by completion, newest first, with fallbacks', () => {
    const tasks = [
      t('a', 'in_progress', { started_at: '2026-04-01T00:00:00Z' }),
      t('b', 'in_progress', { updated_at: '2026-04-03T00:00:00Z' }),
      t('c', 'done', { completed_at: '2026-04-02T00:00:00Z', updated_at: '2026-04-09T00:00:00Z' }),
      t('d', 'done', { updated_at: '2026-04-05T00:00:00Z' }),
      t('e', 'done'),
    ];
    const board = boardOf(tasks, tasks, all);
    expect(ids(board.find((c) => c.id === 'in_progress')!.cards)).toEqual(['b', 'a']);
    expect(ids(board.find((c) => c.id === 'done')!.cards)).toEqual(['d', 'c', 'e']);
  });

  it('readiness is atm’s, whatever the filters show; so is Next up', () => {
    const allTasks = [t('T-1', 'todo'), t('T-2', 'todo', { dependencies: ['T-3'], derived: said() }), t('T-3', 'done')];
    const todo = boardOf([allTasks[1]], allTasks, { ...all, nextUp: 'T-1' })[0];
    expect(todo.cards[0].readiness).toEqual({ ready: true });
    // T-1 (hidden by the filter) is still the loop's next pick
    expect(todo.cards[0].nextUp).toBe(false);
  });
});

describe('a custom vocabulary', () => {
  const vocab = vocabulary({
    statuses: [
      { id: 'backlog', label: 'Backlog', kind: 'todo' },
      { id: 'doing', label: 'Doing', kind: 'active' },
      { id: 'awaiting_user', label: 'Awaiting you', kind: 'review' },
      { id: 'shipped', label: 'Shipped', kind: 'done' },
      { id: 'dropped', label: 'Dropped', kind: 'skipped' },
    ],
  });
  const tasks = [
    t('T-1', 'shipped', { phase: 0 }),
    // atm judges by kind: a done-kind dependency is met, a review-kind one isn't
    t('T-2', 'backlog', { phase: 0, dependencies: ['T-1'], derived: said() }),
    t('T-3', 'backlog', { phase: 0, dependencies: ['T-4'], derived: said('T-4') }),
    t('T-4', 'awaiting_user', { phase: 0 }),
    t('T-5', 'dropped', { phase: 0 }),
    t('T-6', 'todo', { phase: 0 }),
  ];
  const options = { ...all, vocab };

  it('makes its columns, in its order and with its labels; skipped-kind columns behind the toggle', () => {
    const board = boardOf(tasks, tasks, options);
    expect(board.map((c) => [c.id, c.label, c.kind])).toEqual([
      ['backlog', 'Backlog', 'todo'],
      ['doing', 'Doing', 'active'],
      ['awaiting_user', 'Awaiting you', 'review'],
      ['shipped', 'Shipped', 'done'],
      // `todo` isn't one of its statuses
      ['other', 'Other', undefined],
    ]);
    expect(boardOf(tasks, tasks, { ...options, showSkipped: true }).map((c) => c.id)).toContain('dropped');
  });

  it('its to-do-kind column shows atm’s readiness', () => {
    const backlog = boardOf(tasks, tasks, options)[0];
    expect(backlog.cards.map((c) => [c.task.id, c.readiness])).toEqual([
      ['T-2', { ready: true }],
      ['T-3', { ready: false, waitingOn: ['T-4'] }],
    ]);
  });

  it('counts done-kind tasks as done in lanes', () => {
    expect(lanesOf(tasks, tasks, options)[0].done).toBe(1);
  });
});

describe('buildLanes', () => {
  it('makes one lane per sprint with progress, all with the same columns (phases read as sprints)', () => {
    const tasks = [
      t('a', 'done', { phase: 0 }),
      t('b', 'todo', { phase: 0 }),
      t('c', 'review', { phase: 1 }),
      t('d', 'in_progress', { phase: 1 }),
    ];
    const sprints = sprintModel({}, withKinds(tasks), DEFAULT_VOCABULARY);
    const lanes = lanesOf(tasks, tasks, { ...all, sprints });
    expect(lanes.map((l) => [l.key, l.index, l.done, l.total])).toEqual([
      ['Phase 0', 0, 1, 2],
      ['Phase 1', 1, 0, 2],
    ]);
    // "Other" exists because of Phase 1; Phase 0 gets it too (empty) so lanes line up
    for (const lane of lanes)
      expect(lane.columns.map((c) => c.id)).toEqual(['todo', 'in_progress', 'in_review', 'blocked', 'done', 'other']);
    expect(lanes[0].columns.find((c) => c.id === 'other')!.cards).toEqual([]);
    expect(ids(lanes[1].columns.find((c) => c.id === 'other')!.cards)).toEqual(['c']);
  });

  it("follows the project's sprint order, leaves out sprints without tasks, and puts the backlog last (SR-7.3)", () => {
    const tasks = sprintsFixture.tasks as Task[];
    const vocab = DEFAULT_VOCABULARY;
    const sprints = sprintModel(sprintsFixture.meta, withKinds(tasks), vocab);
    const lanes = lanesOf(tasks, tasks, { ...all, vocab, sprints });
    expect(lanes.map((l) => [l.key, l.index, l.done, l.total])).toEqual([
      ['Foundations', 0, 1, 1],
      ['Ada Lovelace', 1, 0, 3],
      [BACKLOG, -1, 0, 1],
    ]);
  });

  it('without sprints or phases, every task is in the backlog lane', () => {
    const tasks = [{ id: 'a', name: 'a', type: 'feature', description: '', status: 'todo' } as Task];
    expect(lanesOf(tasks, tasks, all).map((l) => [l.key, l.total])).toEqual([[BACKLOG, 1]]);
  });
});
