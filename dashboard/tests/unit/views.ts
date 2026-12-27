import type {
  DerivedFacts,
  Project,
  Release as StoredRelease,
  Sprint as StoredSprint,
  SprintTally,
  SprintView,
  TaskTallies,
  TaskTally,
} from '$generated/api';
import { filterValues, type FilterGroup } from '../../src/lib/filters';
import { NO_SPRINTS, type Sprint, type SprintModel } from '../../src/lib/sprints';
import type { Task, TasksFile } from '../../src/lib/types';
import { DEFAULT_VOCABULARY, taskKind, type Vocabulary } from '../../src/lib/vocab';
import progress from '../fixtures/progress.json';

const FIGURES = { done: 0, total: 0, percent: 100, added: 0, carried: 0, review_pending: 0 };

/**
 * A task file as stored (a fixture such as sprints.json, which the e2e suite gives atm as its tasks.json), split as
 * atm serves it: the tasks with the project's settings, and its sprints and releases apart, as their own routes give
 * them
 */
export function servedOf(stored: { meta?: object; tasks?: readonly object[] }) {
  const { sprints, releases, ...settings } = (stored.meta ?? {}) as Project & {
    sprints?: StoredSprint[];
    releases?: StoredRelease[];
  };
  const file: TasksFile = { meta: settings, tasks: (stored.tasks ?? []) as Task[] };
  return { file, sprints, releases };
}

/** A sprint as atm serves it, with the figures the test gives (the rest zero) */
export const sprint = (fields: Partial<SprintView> & Pick<SprintView, 'id'>): Sprint => ({
  state: 'planned',
  ...FIGURES,
  ...fields,
});

/**
 * A fake of the sprints atm serves (ATM-720), for unit tests on fixtures: the project's stored sprints (`records`,
 * the fields the test gives), or without them a fixture's phases as sprints ("Phase n", or the phase's name in
 * `vocab`; closed once all its tasks are finished), each task in its sprint. Their figures are zero but `done`. atm's
 * own rules (the phases' names, every figure) are atm-lib's tests; these only give the views something to group by.
 */
export function sprintModel(
  records: readonly Partial<StoredSprint>[] | undefined,
  tasks: readonly Task[],
  vocab: Vocabulary = DEFAULT_VOCABULARY,
): SprintModel {
  const kind = (t: Task) => vocab.statuses.find((s) => s.id === t.status)?.kind;
  if (records) {
    const sprints = records
      .filter((s) => typeof s?.id === 'string' && s.id)
      .map((s) => sprint({ ...(s as Partial<SprintView>), id: s.id! }));
    const byName = new Map(sprints.map((s) => [s.id.toLowerCase(), s.id]));
    const sprintOf = (t: Task) => (typeof t.sprint === 'string' ? byName.get(t.sprint.toLowerCase()) : undefined);
    for (const s of sprints) s.done = tasks.filter((t) => sprintOf(t) === s.id && kind(t) === 'done').length;
    const backlog = tasks.filter((t) => !sprintOf(t) && !['done', 'skipped'].includes(kind(t) ?? '')).length;
    return { sprints, derived: false, backlog, sprintOf };
  }
  const phases = [
    ...new Set([...vocab.phaseNames.keys(), ...tasks.flatMap((t) => (typeof t.phase === 'number' ? [t.phase] : []))]),
  ];
  if (!phases.length) return { sprints: [], derived: false, backlog: 0, sprintOf: () => undefined };
  const names = new Map(phases.sort((a, b) => a - b).map((p) => [p, vocab.phaseNames.get(p) ?? `Phase ${p}`]));
  const sprintOf = (t: Task) => (typeof t.phase === 'number' ? names.get(t.phase) : undefined);
  const sprints = [...names.values()].map((id) => {
    const own = tasks.filter((t) => sprintOf(t) === id);
    const finished = own.length > 0 && own.every((t) => ['done', 'skipped'].includes(kind(t) ?? ''));
    return sprint({ id, state: finished ? 'closed' : 'planned', done: own.filter((t) => kind(t) === 'done').length });
  });
  return { sprints, derived: true, backlog: 0, sprintOf };
}

/** What atm derives for a task, as the test gives it: atm's answers always there are empty or their defaults */
export const derived = (fields: Partial<DerivedFacts> = {}): DerivedFacts => ({
  ready: false,
  waiting_for: [],
  priority: '',
  effective_review: 'async',
  agent_work: false,
  archived: false,
  ...fields,
});

export function viewed(task: Task, facts: Partial<DerivedFacts>): Task {
  return { ...task, derived: derived({ ...task.derived, ...facts }) };
}

/** A project's vocabulary as atm serves it (ATM-718): the defaults, with the lists the test gives */
export const vocabulary = (lists: Partial<Vocabulary>): Vocabulary => ({ ...DEFAULT_VOCABULARY, ...lists });

/** `tasks` with the kind atm gives each (`derived.kind`): its status's in `vocab` (the defaults unless given); none
 * for a status the vocabulary doesn't define */
export function withKinds<T extends Task>(tasks: readonly T[], vocab: Vocabulary = DEFAULT_VOCABULARY): T[] {
  return tasks.map((t) => {
    const kind = vocab.statuses.find((s) => s.id === t.status)?.kind;
    const work = t.derived?.work ?? workOf(t, kind);
    const stage = t.derived?.stage ?? stageOf(t, kind);
    const resolution = t.derived?.resolution ?? resolutionOf(t, kind);
    const more = { ...(work ? { work } : {}), ...(stage ? { stage } : {}), ...(resolution ? { resolution } : {}) };
    return kind ? { ...t, derived: { ...t.derived, kind, ...more } as Task['derived'] } : t;
  }) as T[];
}

function stageOf(t: Task, kind: string | undefined): string | undefined {
  if (kind !== 'done') return undefined;
  if (t.merged_at) return 'merged';
  return t.pr && typeof t.pr === 'object' && typeof t.pr.number === 'number' ? 'in_pr' : 'done';
}

function resolutionOf(t: Task, kind: string | undefined): string | undefined {
  if (kind === 'done') return t.resolution || 'done';
  if (kind === 'skipped') return t.resolution || 'wont_do';
  return undefined;
}

/**
 * A fake of atm's links and places (ATM-719) for unit tests on fixtures, over the project's `tasks` and its stored
 * sprints (`records`): the links pointing at each task (`required_by`, `related_by`, `duplicated_by`), its release
 * (its own, else its sprint's: `effective_release`) and whether it is left open in a closed sprint
 * (`in_closed_sprint`). atm's rules are atm-lib's (`tasks::Backlinks`, `query`), tested there; this gives the panels
 * what atm would.
 */
export function withLinks<T extends Task>(tasks: readonly T[], records: readonly Partial<StoredSprint>[] = []): T[] {
  const sprints = records.filter((s) => s && typeof s.id === 'string');
  const sprintOf = (t: Task) =>
    typeof t.sprint === 'string' ? sprints.find((s) => s.id!.toLowerCase() === t.sprint!.toLowerCase()) : undefined;
  const pointing = (t: Task, at: (other: Task) => boolean) =>
    tasks.filter((other) => other.id !== t.id && at(other)).map((other) => other.id);
  return tasks.map((t) => {
    const own = (t.related ?? []).filter((id) => typeof id === 'string');
    const kind = t.derived?.kind;
    const sprint = sprintOf(t);
    const release = t.release ?? sprint?.release;
    const links = {
      required_by: pointing(t, (o) => (o.dependencies ?? []).includes(t.id)),
      related_by: pointing(t, (o) => (o.related ?? []).includes(t.id) && !own.includes(o.id)),
      duplicated_by: pointing(t, (o) => o.duplicate_of === t.id),
    };
    const more = {
      ...Object.fromEntries(Object.entries(links).filter(([, ids]) => ids.length)),
      ...(release ? { effective_release: release } : {}),
      ...(sprint?.state === 'closed' && kind !== 'done' && kind !== 'skipped' ? { in_closed_sprint: true } : {}),
    };
    return { ...t, derived: { ...more, ...t.derived } as Task['derived'] };
  }) as T[];
}

function workOf(t: Task, kind: string | undefined): DerivedFacts['work'] {
  const time = (iso: string | undefined) => (iso && !Number.isNaN(Date.parse(iso)) ? iso : undefined);
  const from = time(t.started_at);
  if (!from || !['active', 'review', 'done'].includes(kind ?? '')) return undefined;
  const to =
    kind === 'active'
      ? from
      : (time(t.review_requested_at) ?? time(kind === 'done' ? t.completed_at : t.updated_at) ?? from);
  const [start, end] = [Date.parse(from), Date.parse(to)];
  if (end < start) return undefined;
  const by = t.started_by ?? t.agent;
  return {
    minutes: (end - start) / 60_000,
    live: kind === 'active',
    spans: [{ from, to: new Date(end).toISOString(), ...(by ? { by } : {}) }],
  };
}

const PROGRESS_NO_AGENT_WORK = new Set([
  'T-001',
  'T-002',
  'T-003',
  'T-004',
  'T-005',
  'T-006',
  'T-007',
  'T-008',
  'T-010',
  'T-016',
]);
export const progressTasks: Task[] = withKinds(
  (progress.tasks as Task[]).map((x) => viewed(x, { agent_work: !PROGRESS_NO_AGENT_WORK.has(x.id) })),
);

/**
 * A fake of atm's tally (ATM-1221, `tally::task_tallies`) for unit tests on fixtures: the working tasks and the
 * archive's, each counted by sprint (`model`'s: the backlog last) and kind, with the values each filter offers by the
 * page's filter rule (filters.ts filterValues). atm's rule is atm-lib's `tally` tests'; this gives the header, the
 * scope bar and the filters what atm would.
 */
export function tallyOf(
  tasks: readonly Task[],
  archived: readonly Task[] = [],
  vocab: Vocabulary = DEFAULT_VOCABULARY,
  model: SprintModel = NO_SPRINTS,
): TaskTallies {
  const one = (list: readonly Task[]): TaskTally => {
    const sprints = new Map<string | null, SprintTally>();
    for (const t of list) {
      const key = model.sprintOf(t) ?? null;
      const s = sprints.get(key) ?? {
        sprint: key,
        tasks: 0,
        open_in_closed: 0,
        kinds: { todo: 0, active: 0, review: 0, blocked: 0, done: 0, skipped: 0 },
      };
      s.tasks++;
      if (t.derived?.in_closed_sprint) s.open_in_closed++;
      s.kinds[taskKind(t) ?? 'todo']++;
      sprints.set(key, s);
    }
    const created = list.map((t) => Date.parse(t.created_at ?? '')).filter((at) => !Number.isNaN(at));
    const values = (group: FilterGroup) => {
      const counts = new Map<string, number>();
      for (const t of list)
        for (const v of new Set(filterValues(group, t, vocab, model).filter(Boolean)))
          counts.set(v, (counts.get(v) ?? 0) + 1);
      return [...counts].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)).map(([value, tasks]) => ({ value, tasks }));
    };
    const resolutions = new Map<string, number>();
    for (const t of list) {
      const r = t.derived?.resolution ?? resolutionOf(t, taskKind(t));
      if (r) resolutions.set(r, (resolutions.get(r) ?? 0) + 1);
    }
    const facet = (group: FilterGroup) => ({
      tasks: list.length,
      values: values(group),
      none: list.filter((t) => filterValues(group, t, vocab, model).filter(Boolean).length === 0).length,
    });
    const bySprint = new Map<string, number>();
    for (const t of list) {
      const key = model.sprintOf(t);
      if (key !== undefined) bySprint.set(key, (bySprint.get(key) ?? 0) + 1);
    }
    return {
      tasks: list.length,
      sprints: [...sprints.values()].sort((a, b) =>
        a.sprint === null ? 1 : b.sprint === null ? -1 : a.sprint.localeCompare(b.sprint),
      ),
      values: {
        release: values('release'),
        component: values('component'),
        type: values('type'),
        status: values('status'),
        priority: values('priority'),
        label: values('label'),
        agent: values('agent'),
        stage: values('stage'),
      },
      ...(created.length ? { first_created: new Date(Math.min(...created)).toISOString() } : {}),
      problems: list.reduce((n, t) => n + (t.derived?.problems?.length ?? 0), 0),
      resolutions: [...resolutions].map(([value, tasks]) => ({ value, tasks }) as TaskTally['resolutions'][number]),
      facets: {
        matching: list.length,
        sprint: {
          tasks: list.length,
          values: [...bySprint]
            .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
            .map(([value, tasks]) => ({ value, tasks })),
          none: list.filter((t) => model.sprintOf(t) === undefined).length,
        },
        release: facet('release'),
        component: facet('component'),
        type: facet('type'),
        status: facet('status'),
        priority: facet('priority'),
        stage: facet('stage'),
        label: facet('label'),
        agent: facet('agent'),
      },
    };
  };
  return { working: one(tasks), archived: one(archived) };
}

/** A task, with atm's answer of whether agent work is left on it */
export const taskWith = (id: string, status: string, extra: Partial<Task> = {}, agentWork = true): Task =>
  withKinds([
    viewed({ id, name: id, phase: 0, type: 'feature', description: '', status, ...extra }, { agent_work: agentWork }),
  ])[0];
