import type { Board, BoardColumn, NeedsYouCounts, ProjectSummary, ReviewForYou, TaskForYou } from '$generated/api';

const column = (): BoardColumn => ({ count: 0, cards: [] });

const noneNeedYou = (): NeedsYouCounts => ({ review: 0, blocked_on_user: 0, together: 0, code_reviews: 0 });

export const emptyBoard = (): Board => ({
  todo: column(),
  active: column(),
  review: column(),
  blocked: column(),
  done: column(),
});

const tasksFor = (needs: NeedsYouCounts): TaskForYou[] =>
  (
    [
      ['review', needs.review],
      ['blocked', needs.blocked_on_user],
      ['together', needs.together ?? 0],
    ] as const
  ).flatMap(([reason, n]) =>
    Array.from({ length: n }, (_, i) => ({
      id: `${reason}-${i + 1}`,
      name: `Task ${reason} ${i + 1}`,
      reason,
      in_active_sprint: true,
    })),
  );
const reviewsFor = (needs: NeedsYouCounts): ReviewForYou[] =>
  Array.from({ length: needs.code_reviews ?? 0 }, (_, i) => ({
    id: `review-${i + 1}`,
    reference: `CR-${i + 1}`,
    title: `Review ${i + 1}`,
    why: 'review',
    in_active_sprint: true,
  }));

/** A summary of `fields`; its counts by scope, unless given, its `needs_you` in both (no task outside a sprint), and
 * its items waiting on you, unless given, as many as its `needs_you` counts, all in the active sprint */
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
    needs_you_tasks: tasksFor(needs),
    needs_you_reviews: reviewsFor(needs),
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
