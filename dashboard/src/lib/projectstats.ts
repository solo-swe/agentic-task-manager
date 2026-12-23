// The Project tab's Stats (docs/project-stats-proposal.md §4, T-253): the project's numbers over its whole history, and
// the time per task, as atm works them out (ATM-722: the stats route's `stats` and `histogram`, atm-lib's
// `stats::time`). No git calls: commits and PRs are what atm recorded on tasks.
import type { ProjectStats as StatsAnswer, TimedTask as ServedTimedTask } from '$generated/api';

export interface ProjectStats {
  /** The earliest created_at, else meta.created; null when neither is known */
  started: number | null;
  /** From the first task start to the last completion, or to now while tasks are open; null without a start */
  duration: { from: number; to: number; ongoing: boolean } | null;
  /** Archived tasks counted as what they are */
  tasks: { total: number; done: number; open: number; skipped: number };
  /** The project's sprints, and how many are closed (T-323) */
  sprints: { total: number; closed: number };
  /** Tasks with a recorded commit: one per task, the commit atm made when finishing it */
  taskCommits: number;
  /** Distinct pull requests recorded on tasks; null for a project that pushes straight to its branch */
  pullRequests: number | null;
  /** Work time, parallel agents adding up; split into tasks agents did alone and those done with you */
  agentMs: number;
  aloneMs: number;
  withYouMs: number;
  /** The most agents working at the same moment */
  maxAgents: number;
  /** Agent time ÷ time with at least one agent working; null without work */
  parallelism: number | null;
}

/** No numbers yet (before atm has answered) */
export const NO_STATS: ProjectStats = {
  started: null,
  duration: null,
  tasks: { total: 0, done: 0, open: 0, skipped: 0 },
  sprints: { total: 0, closed: 0 },
  taskCommits: 0,
  pullRequests: null,
  agentMs: 0,
  aloneMs: 0,
  withYouMs: 0,
  maxAgents: 0,
  parallelism: null,
};

/** atm's numbers as the Stats panel reads them */
export function numbersOf(stats: StatsAnswer | null | undefined): ProjectStats {
  const s = stats?.stats;
  if (!s) return NO_STATS;
  return {
    started: s.started,
    duration: s.duration,
    tasks: s.tasks,
    sprints: s.sprints,
    taskCommits: s.task_commits,
    pullRequests: s.pull_requests,
    agentMs: s.agent_ms,
    aloneMs: s.alone_ms,
    withYouMs: s.with_you_ms,
    maxAgents: s.max_agents,
    parallelism: s.parallelism,
  };
}

// ---- time per task: a histogram (§4.1, T-254) ----

export interface TimedTask {
  id: string;
  /** Its key, with task keys (lib/keys.ts) */
  key?: string;
  name: string;
  minutes: number;
  /** Done with you (`with: user`): its time includes working with you */
  withYou: boolean;
}

export interface TimeBin {
  /** Lower bound in minutes; the last bin has no upper bound */
  from: number;
  to: number;
  label: string;
  alone: TimedTask[];
  withYou: TimedTask[];
}

export interface TimeHistogram {
  bins: TimeBin[];
  /** Median minutes of each kind, null without tasks of that kind */
  medianAlone: number | null;
  medianWithYou: number | null;
  /** Over all timed tasks; null without any */
  min: number | null;
  max: number | null;
  average: number | null;
  /** The five slowest, slowest first */
  slowest: TimedTask[];
}

const timed = (t: ServedTimedTask): TimedTask => ({
  id: t.id,
  ...(t.key !== null ? { key: t.key } : {}),
  name: t.name ?? '',
  // Null only when it isn't a number (serde's NaN)
  minutes: t.minutes ?? 0,
  withYou: t.with_you,
});

/** atm's time per task as the histogram reads it; none before atm has answered */
export function histogramOf(stats: StatsAnswer | null | undefined): TimeHistogram | null {
  const h = stats?.histogram;
  if (!h) return null;
  return {
    bins: h.bins.map((b) => ({
      from: b.from,
      // The last bin has no upper bound
      to: b.to ?? Infinity,
      label: b.label,
      alone: b.alone.map(timed),
      withYou: b.with_you.map(timed),
    })),
    medianAlone: h.median_alone,
    medianWithYou: h.median_with_you,
    min: h.min,
    max: h.max,
    average: h.average,
    slowest: h.slowest.map(timed),
  };
}
