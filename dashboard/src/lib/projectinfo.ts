// The Project tab's Information (docs/project-stats-proposal.md §3, T-252): who worked on the project, how it pushes,
// and its vocabularies with how many tasks use each entry. Over the history (archived tasks too), whatever the filters,
// as atm counts it (ATM-722's stats, ATM-1230's tally).
import type { ProjectStats } from '$generated/api';
import { NO_SPRINTS, type SprintModel, type SprintState } from './sprints';
import {
  DEFAULT_VOCABULARY,
  kindOf,
  labelOrder,
  labelText,
  statusLabel,
  typeLabel,
  type StatusKind,
  type Vocabulary,
} from './vocab';

export interface Person {
  name: string;
  created: number;
  started: number;
  completed: number;
}

export interface AgentsSummary {
  /** Distinct agent sessions (claude:…) */
  sessions: number;
  started: number;
  completed: number;
  /** Work time of the tasks agents started (or nobody recorded), parallel agents adding up */
  agentMs: number;
}

/** The people and the agents, as atm counts them (ATM-722: the stats route's `actors`): the people with the tasks they
 * created, started and completed, most active first; the agents in one summary. None before atm has answered */
export function actorsOf(stats: ProjectStats | null | undefined): { people: Person[]; agents: AgentsSummary } {
  const served = stats?.actors;
  const agents = served?.agents;
  return {
    people: served?.people ?? [],
    agents: {
      sessions: agents?.sessions ?? 0,
      started: agents?.started ?? 0,
      completed: agents?.completed ?? 0,
      agentMs: agents?.agent_ms ?? 0,
    },
  };
}

export interface VocabCounts {
  /** The sprints in the planning order (active, planned, closed most recent first) with their task counts (T-323):
   * atm's (ATM-720), its tasks but the skipped ones */
  sprints: { id: string; state: SprintState; count: number }[];
  /** Unfinished tasks in no sprint, as `atm sprint list` counts them */
  backlog: number;
  /** meta.labels first, in its order (also unused ones), then labels only the tasks use */
  labels: { id: string; text: string; count: number; listed: boolean }[];
  types: { id: string; label: string; count: number }[];
  statuses: { id: string; label: string; kind: StatusKind | undefined; count: number }[];
  priorities: { id: string; label: string; count: number; isDefault: boolean }[];
}

/** How many tasks use each type, status, priority (the effective one) and label, as atm's tally counts them (ATM-1230) */
export type VocabUses = Record<'type' | 'status' | 'priority' | 'label', ReadonlyMap<string, number>>;

/** Each vocabulary entry with how many tasks use it; entries the tasks use but the vocabulary lacks come last */
export function vocabCounts(
  uses: VocabUses,
  vocab: Vocabulary = DEFAULT_VOCABULARY,
  model: SprintModel = NO_SPRINTS,
): VocabCounts {
  const backlog = model.backlog;
  const inState = (state: SprintState) => model.sprints.filter((s) => s.state === state);
  const sprints = [...inState('active'), ...inState('planned'), ...inState('closed').reverse()].map((s) => ({
    id: s.id,
    state: s.state,
    count: s.total,
  }));

  const labelUse = uses.label;
  const labels = [...new Set([...vocab.labels.map((l) => l.id), ...labelUse.keys()])]
    .sort(labelOrder(vocab))
    .map((id) => ({
      id,
      text: labelText(vocab, id),
      count: labelUse.get(id) ?? 0,
      listed: vocab.labels.some((l) => l.id === id),
    }));

  const { type: typeUse, status: statusUse, priority: priorityUse } = uses;
  // The vocabulary's IDs, then the ones only tasks use
  const ids = (defined: { id: string }[], use: ReadonlyMap<string, number>) => [
    ...defined.map((d) => d.id),
    ...[...use.keys()].filter((id) => !defined.some((d) => d.id === id)).sort(),
  ];
  return {
    sprints,
    backlog,
    labels,
    types: ids(vocab.types, typeUse).map((id) => ({ id, label: typeLabel(vocab, id), count: typeUse.get(id) ?? 0 })),
    statuses: ids(vocab.statuses, statusUse).map((id) => ({
      id,
      label: statusLabel(vocab, id),
      kind: kindOf(vocab, id),
      count: statusUse.get(id) ?? 0,
    })),
    priorities: vocab.priorities.map((p) => ({
      ...p,
      count: priorityUse.get(p.id) ?? 0,
      isDefault: p.id === vocab.defaultPriority,
    })),
  };
}
