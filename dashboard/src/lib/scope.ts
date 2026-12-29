import { ACTIVE, BACKLOG } from './filters';
import { activeSprint, type Sprint, type SprintModel } from './sprints';

/** A set of tasks by kind of status; `total` leaves the skipped ones out, as every progress figure does (T-162) */
export interface ScopeCounts {
  total: number;
  done: number;
  todo: number;
  active: number;
  review: number;
  blocked: number;
  skipped: number;
}

export type Scope =
  | { kind: 'none' }
  | { kind: 'all'; active?: Sprint; last?: Sprint; next?: Sprint }
  | { kind: 'sprint'; sprint: Sprint; follows: boolean }
  | { kind: 'backlog' }
  | { kind: 'several'; names: string[] };

/** The sprint closed last: the latest end, else the last closed one listed */
export function lastClosed(model: SprintModel): Sprint | undefined {
  const closed = model.sprints.filter((s) => s.state === 'closed');
  const ended = closed.filter((s) => s.end).sort((a, b) => Date.parse(a.end!) - Date.parse(b.end!));
  return ended.at(-1) ?? closed.at(-1);
}

/** The scope `selected` (the Sprint filter as it applies, lib/filters.ts sprintSelection) gives */
export function scopeOf(model: SprintModel, selected: ReadonlySet<string>): Scope {
  if (!model.sprints.length) return { kind: 'none' };
  const active = activeSprint(model);
  const find = (value: string) =>
    value === ACTIVE ? active : model.sprints.find((s) => s.id.toLowerCase() === value.toLowerCase());
  if (selected.size === 0) {
    return active
      ? { kind: 'all', active }
      : { kind: 'all', last: lastClosed(model), next: model.sprints.find((s) => s.state === 'planned') };
  }
  if (selected.size === 1) {
    const [value] = selected;
    if (value === BACKLOG) return { kind: 'backlog' };
    const sprint = find(value);
    if (sprint) return { kind: 'sprint', sprint, follows: value === ACTIVE };
  }
  const picked = new Set([...selected].map((v) => find(v)?.id ?? v));
  return {
    kind: 'several',
    names: [
      ...model.sprints.filter((s) => picked.has(s.id)).map((s) => s.id),
      ...(selected.has(BACKLOG) ? ['Backlog'] : []),
    ],
  };
}
