import type { Task } from './types';

/** How far the work has got: shipped in a release, merged into the base branch, on a branch only, or on none */
export type WorkPlaceKind = 'released' | 'merged' | 'branch' | 'loose';

export interface WorkPlace {
  kind: WorkPlaceKind;
  /** The card's chip: "v0.52.0", "In main", "fast-releases", "Not in main" */
  chip: string;
  /** The sentence the details show and the chip's title: "On fast-releases, not in main yet" */
  sentence: string;
}

/** Where `task`'s work is, as atm says it; null without a placed commit */
export function workPlaceOf(task: Task): WorkPlace | null {
  const location = task.derived?.commit_location;
  if (!location) return null;
  const { base, branch, release } = location;
  if (release) return { kind: 'released', chip: release, sentence: `Released in ${release}` };
  if (location.in_base) return { kind: 'merged', chip: `In ${base}`, sentence: `In ${base}` };
  if (branch) return { kind: 'branch', chip: branch, sentence: `On ${branch}, not in ${base} yet` };
  return { kind: 'loose', chip: `Not in ${base}`, sentence: `On no branch, not in ${base}` };
}
