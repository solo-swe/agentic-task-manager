// A project's summary as the server sends it (atm-lib's ProjectSummary, ATM-1197): every field, for a project with
// nothing going on; a test changes what it is about.
import type { Board, BoardColumn, NeedsYouCounts, ProjectSummary } from '$generated/api';

const column = (): BoardColumn => ({ count: 0, cards: [] });

const noneNeedYou = (): NeedsYouCounts => ({ review: 0, blocked_on_user: 0, together: 0, code_reviews: 0 });

export const emptyBoard = (): Board => ({
  todo: column(),
  active: column(),
  review: column(),
  blocked: column(),
  done: column(),
});

/** A summary of `fields`; its counts by scope, unless given, its `needs_you` in both (no task outside a sprint) */
export function summary(fields: Partial<ProjectSummary> = {}): ProjectSummary {
  const needs = fields.needs_you ?? noneNeedYou();
  return {
    total: 0,
    done: 0,
    skipped: 0,
    percent: 0,
    active_sprint: null,
    recent_sprints: null,
    agents_working: 0,
    working: [],
    next: [],
    last_done: null,
    needs_you: needs,
    needs_you_by_scope: { all: needs, active_sprint: needs },
    needs_you_tasks: [],
    needs_you_reviews: [],
    git: { branch: null, pr: null },
    description: null,
    key: null,
    last_activity: null,
    completions_14d: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    board: emptyBoard(),
    board_active_sprint: null,
    stats: { started: null, tasks: 0, agent_minutes: 0 },
    progress: { done: 0, total: 0, open_releases: [], done_days: [], burndown: [], forecast: null },
    inbox: { open: 0, questions: 0 },
    ...fields,
  };
}

/** A summary from an older server, without the fields it didn't send yet (the dashboard still copes with one) */
export function olderServer(numbers: ProjectSummary, ...without: (keyof ProjectSummary)[]): ProjectSummary {
  const older: Partial<ProjectSummary> = { ...numbers };
  for (const key of without) delete older[key];
  return older as ProjectSummary;
}
