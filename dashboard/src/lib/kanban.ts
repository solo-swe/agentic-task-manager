import { BACKLOG } from './filters';
import type { TaskPageAnswer } from './load';
import type { SeededPage } from './tasks/list-source.svelte';
import type { Task } from './types';
import { DEFAULT_VOCABULARY, type StatusKind, type Vocabulary } from './vocab';

/** A column per status of the vocabulary, plus "other" for statuses nobody defines. */
export type ColumnId = string;
export const OTHER_COLUMN = 'other';

export type Readiness = { ready: true } | { ready: false; waitingOn: string[] };

export interface KanbanCard {
  task: Task;
  /** Only for todo-kind tasks */
  readiness?: Readiness;
  /** The task /atm-loop-tasks would pick next (atm's answer, BoardOptions.nextUp) */
  nextUp: boolean;
}

export interface KanbanColumn {
  id: ColumnId;
  label: string;
  /** undefined for the Other column */
  kind: StatusKind | undefined;
  cards: KanbanCard[];
}

export interface BoardOptions {
  showSkipped: boolean;
  /** The dashboard's status filter (empty means all statuses): only shows a skipped-kind column it names */
  statusFilter: ReadonlySet<string>;
  /** The project's vocabularies; the defaults when absent */
  vocab?: Vocabulary;
  /** Whether Review is on (ATM-1119; on when absent): off, a review-kind column shows only while a task is in it, so
   * none is hidden */
  reviews?: boolean;
}

/** A column of the paged board (ATM-1236): its status (OTHER_COLUMN: those the vocabulary doesn't define, `statuses`) */
export interface BoardColumn {
  id: ColumnId;
  label: string;
  kind: StatusKind | undefined;
  /** The statuses its query names */
  statuses: string[];
}

/**
 * The paged board's columns (ATM-1236): each status of the vocabulary in its order (a
 * status filter empties columns, it doesn't remove them), a skipped-kind column behind its toggle or when the status
 * filter names it, with Review off a review-kind column while a task is in it; the Other column while the filters keep
 * a task of a status the vocabulary doesn't define (and the status filter, when on, names it). `used` holds the statuses some task has (the tally's values),
 * `kept` those the filters keep but the status filter (its facet's values).
 */
export function boardColumns(
  used: ReadonlySet<string>,
  kept: ReadonlySet<string>,
  { showSkipped, statusFilter, vocab = DEFAULT_VOCABULARY, reviews = true }: BoardOptions,
): BoardColumn[] {
  const known = new Set(vocab.statuses.map((s) => s.id));
  const columns: BoardColumn[] = vocab.statuses
    .filter((s) => {
      if (s.kind === 'review' && !reviews) return used.has(s.id);
      return s.kind !== 'skipped' || showSkipped || statusFilter.has(s.id);
    })
    .map((s) => ({ id: s.id, label: s.label, kind: s.kind, statuses: [s.id] }));
  const others = [...kept].filter((s) => !known.has(s) && (statusFilter.size === 0 || statusFilter.has(s)));
  if (others.length) columns.push({ id: OTHER_COLUMN, label: 'Other', kind: undefined, statuses: others });
  return columns;
}

/** Where the List's source keeps a board column's pages: its lane's (none, or a sprint's ID or BACKLOG) and its own */
export function columnKey(column: Pick<BoardColumn, 'id'>, lane?: string): string {
  return `board:${lane ?? ''}:${column.id}`;
}

/** The board's columns' first pages as the kanban route answered them (ATM-1352), each under its key with the query
 * its next pages are asked by (`query`, the List's for the filters on); a column the status filter leaves empty is
 * left out */
export function seededColumns(
  columns: readonly { statuses: string[]; page: TaskPageAnswer }[],
  vocab: Vocabulary,
  query: URLSearchParams,
): Map<string, SeededPage> {
  const seeded = new Map<string, SeededPage>();
  for (const { statuses, page } of columns) {
    const status = statuses.length === 1 ? vocab.statuses.find((s) => s.id === statuses[0]) : undefined;
    const column: BoardColumn = status
      ? { id: status.id, label: status.label, kind: status.kind, statuses }
      : { id: OTHER_COLUMN, label: 'Other', kind: undefined, statuses };
    const asked = columnQuery(query, column);
    if (asked) seeded.set(columnKey(column), { query: asked, answer: page });
  }
  return seeded;
}

/** The order atm reads a column of `kind` in (ATM-1237's orders): To Do ready first, In progress the last started,
 * Done the last completed, the others by number */
export function columnOrder(kind: StatusKind | undefined): string {
  if (kind === 'todo') return 'ready_first';
  if (kind === 'active') return 'recently_started';
  if (kind === 'done') return 'recently_completed';
  return 'phase';
}

/**
 * A column's query (ATM-1236): the board's filters (`query`, lib/tasks/list-query.ts's) with the column's statuses in
 * place of the status filter's and its order, its tasks as a card shows them (ATM-1360); in a swimlane, the lane's
 * sprint too (`lane`: its ID or BACKLOG). None when the status filter leaves the column empty.
 */
export function columnQuery(query: URLSearchParams, column: BoardColumn, lane?: string): URLSearchParams | null {
  const filtered = query.getAll('status');
  const statuses = filtered.length ? column.statuses.filter((s) => filtered.includes(s)) : column.statuses;
  if (!statuses.length) return null;
  const asked = new URLSearchParams(query);
  asked.delete('status');
  for (const s of statuses) asked.append('status', s);
  asked.set('sort', columnOrder(column.kind));
  asked.set('fields', 'card');
  if (lane !== undefined) {
    asked.delete('sprint');
    asked.delete('backlog');
    if (lane === BACKLOG) asked.set('backlog', 'true');
    else asked.set('sprint', lane);
  }
  return asked;
}

/** A column's cards from its tasks in atm's order: a to-do task's readiness, the one atm takes next marked */
export function columnCards(tasks: readonly Task[], kind: StatusKind | undefined, nextUp: string | null): KanbanCard[] {
  return tasks.map((task) => ({
    task,
    ...(kind === 'todo' ? { readiness: readiness(task) } : {}),
    nextUp: nextUp !== null && task.id === nextUp,
  }));
}

/**
 * Whether a to-do task can start, and what it waits for: as atm says it (the task's `derived` values from the API,
 * T-366), which counts an archived dependency as done. Every task comes with them, a linked worktree's copy too
 * (worked out in its worktree, T-387); one without them isn't called ready.
 */
export function readiness(task: Task): Readiness {
  const derived = task.derived;
  return derived?.ready === true ? { ready: true } : { ready: false, waitingOn: derived?.waiting_for ?? [] };
}
