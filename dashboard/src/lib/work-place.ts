// Where a task's work is (ATM-1217, from ATM-1165 and ADR-017 §2): its recorded commit placed by git's refs as atm
// reads them now (`derived.commit_location`): the release that shipped it, else whether the base branch has it, else
// the branch holding it. Derived, never a status: the same task is done in every worktree, and this says where its work
// has got to. None for a task without a commit, or one this clone doesn't have.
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
  // A branch that held it was deleted before its merge, or its commit is only in a worktree's detached state
  return { kind: 'loose', chip: `Not in ${base}`, sentence: `On no branch, not in ${base}` };
}
