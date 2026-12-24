import { BACKLOG } from './filters';
import { compareTasks } from './keys';
import { NO_SPRINTS, type SprintModel } from './sprints';
import type { Task } from './types';
import { DEFAULT_VOCABULARY, priorityOf, taskKind, priorityRank, type StatusKind, type Vocabulary } from './vocab';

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
  /** The project's sprints, for the lanes */
  sprints?: SprintModel;
  /** The task the loop takes next, as atm says it: the project summary's `next` from api/projects (T-321) */
  nextUp?: string | null;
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
 * The paged board's columns (ATM-1236), by the rules of `buildBoard`: each status of the vocabulary in its order (a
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

/** The order atm reads a column of `kind` in (ATM-1237's orders): To Do ready first, In progress the last started,
 * Done the last completed, the others by number */
export function columnOrder(kind: StatusKind | undefined): string {
  if (kind === 'todo') return 'ready_first';
  if (kind === 'active') return 'recently_started';
  if (kind === 'done') return 'recently_completed';
  // The others by phase, then key (an unmigrated project's phases first; without phases, by key: ATM-1240)
  return 'phase';
}

/**
 * A column's query (ATM-1236): the board's filters (`query`, lib/tasks/list-query.ts's) with the column's statuses in
 * place of the status filter's and its order; in a swimlane, the lane's sprint too (`lane`: its ID or BACKLOG). None
 * when the status filter leaves the column empty.
 */
export function columnQuery(query: URLSearchParams, column: BoardColumn, lane?: string): URLSearchParams | null {
  const filtered = query.getAll('status');
  const statuses = filtered.length ? column.statuses.filter((s) => filtered.includes(s)) : column.statuses;
  if (!statuses.length) return null;
  const asked = new URLSearchParams(query);
  asked.delete('status');
  for (const s of statuses) asked.append('status', s);
  asked.set('sort', columnOrder(column.kind));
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

// By number with task keys, else by ID (lib/keys.ts)
const byId = compareTasks;
const byPhaseThenId = (a: Task, b: Task) => a.phase - b.phase || byId(a, b);
const time = (iso: string | undefined) => (iso ? Date.parse(iso) || 0 : 0);
const newestFirst = (when: (t: Task) => string | undefined) => (a: Task, b: Task) =>
  time(when(b)) - time(when(a)) || byId(a, b);

/**
 * Whether a to-do task can start, and what it waits for: as atm says it (the task's `derived` values from the API,
 * T-366), which counts an archived dependency as done. Every task comes with them, a linked worktree's copy too
 * (worked out in its worktree, T-387); one without them isn't called ready.
 */
export function readiness(task: Task): Readiness {
  const derived = task.derived;
  return derived?.ready === true ? { ready: true } : { ready: false, waitingOn: derived?.waiting_for ?? [] };
}

/** The To Do column's order after ready-first: the most urgent priority, then lowest ID. Only for reading the column;
 * which task the loop takes next is atm's to say (`nextUp`, T-321) */
const byPriorityThenId = (vocab: Vocabulary) => (a: Task, b: Task) =>
  priorityRank(vocab, priorityOf(vocab, a)) - priorityRank(vocab, priorityOf(vocab, b)) || byId(a, b);

const ORDER: Partial<Record<StatusKind, (a: Task, b: Task) => number>> = {
  // todo: ready-first is applied on top, see buildBoard
  active: newestFirst((t) => t.started_at ?? t.updated_at),
  done: newestFirst((t) => t.completed_at ?? t.updated_at),
};

/**
 * Columns for the visible (filtered) tasks, in the vocabulary's status order; readiness is atm's (each task's
 * `derived`), next-up atm's too (`nextUp`). `columns` forces a column set (used to keep swimlanes aligned).
 */
export function buildBoard(
  tasks: Task[],
  allTasks: Task[],
  { showSkipped, statusFilter, vocab = DEFAULT_VOCABULARY, nextUp = null, reviews = true }: BoardOptions,
  columns?: ColumnId[],
): KanbanColumn[] {
  const known = new Map(vocab.statuses.map((s) => [s.id, s]));
  const columnOf = (status: string) => (known.has(status) ? status : OTHER_COLUMN);
  const grouped = new Map<ColumnId, Task[]>();
  for (const t of tasks) grouped.set(columnOf(t.status), [...(grouped.get(columnOf(t.status)) ?? []), t]);

  // The columns stay put whatever the filters (a status filter empties columns, it doesn't remove them); a
  // skipped-kind column shows behind its toggle, or when the status filter asks for it; with Review off, a
  // review-kind column while a task (of all of them, so lanes stay aligned) is in it
  const inStatus = (id: ColumnId) => allTasks.some((t) => columnOf(t.status) === id);
  const wanted = (id: ColumnId): boolean => {
    if (id === OTHER_COLUMN) return (grouped.get(OTHER_COLUMN) ?? []).length > 0;
    const kind = known.get(id)!.kind;
    if (kind === 'review' && !reviews) return inStatus(id);
    return kind !== 'skipped' || showSkipped || statusFilter.has(id);
  };

  const ids = columns ?? [...vocab.statuses.map((s) => s.id), OTHER_COLUMN].filter(wanted);
  return ids.map((id) => {
    const def = known.get(id);
    const kind = def?.kind;
    const cards = (grouped.get(id) ?? []).map((task) => ({
      task,
      ...(kind === 'todo' ? { readiness: readiness(task) } : {}),
      nextUp: nextUp !== null && task.id === nextUp,
    }));
    // To Do: ready first (see below), then by priority and ID
    const order = kind === 'todo' ? byPriorityThenId(vocab) : ((kind && ORDER[kind]) ?? byPhaseThenId);
    cards.sort((a, b) => {
      if (kind === 'todo') {
        const ready = Number(b.readiness!.ready) - Number(a.readiness!.ready);
        if (ready) return ready;
      }
      return order(a.task, b.task);
    });
    return { id, label: def?.label ?? 'Other', kind, cards };
  });
}

export interface KanbanLane {
  /** The sprint's ID, or BACKLOG */
  key: string;
  /** Its place in the project's sprints (for its color); -1 for the backlog */
  index: number;
  done: number;
  total: number;
  columns: KanbanColumn[];
}

/** One swimlane per sprint with tasks, in the project's order, the backlog last (FR-3.7, SR-7.3); all with the
 * same columns as the ungrouped board so they line up. */
export function buildLanes(tasks: Task[], allTasks: Task[], options: BoardOptions): KanbanLane[] {
  const model = options.sprints ?? NO_SPRINTS;
  const columns = buildBoard(tasks, allTasks, options).map((c) => c.id);
  const keyOf = (t: Task) => model.sprintOf(t) ?? BACKLOG;
  const present = new Set(tasks.map(keyOf));
  const keys = [...model.sprints.map((s) => s.id), BACKLOG].filter((key) => present.has(key));
  return keys.map((key) => {
    const own = tasks.filter((t) => keyOf(t) === key);
    return {
      key,
      index: model.sprints.findIndex((s) => s.id === key),
      done: own.filter((t) => taskKind(t) === 'done').length,
      total: own.length,
      columns: buildBoard(own, allTasks, options, columns),
    };
  });
}
