import { describe, expect, it } from 'vitest';
import type { CommitLocation } from '$generated/api';
import type { Task } from '../../src/lib/types';
import { workPlaceOf } from '../../src/lib/work-place';

function task(location?: Partial<CommitLocation>): Task {
  return {
    id: 'T-1',
    name: 'One',
    status: 'done',
    derived: location ? { commit_location: { commit: 'abc1234', base: 'main', in_base: false, ...location } } : {},
  } as unknown as Task;
}

describe('workPlaceOf (ATM-1217)', () => {
  it('none without a placed commit', () => {
    expect(workPlaceOf(task())).toBeNull();
    expect(workPlaceOf({ id: 'T-1', name: 'One', status: 'done' } as Task)).toBeNull();
  });

  it.each([
    [
      'a release has it, whatever else does',
      { release: 'v0.52.0', in_base: true, branch: 'dev' },
      { kind: 'released', chip: 'v0.52.0', sentence: 'Released in v0.52.0' },
    ],
    [
      'the base has it, on a branch too',
      { in_base: true, branch: 'dev' },
      { kind: 'merged', chip: 'In main', sentence: 'In main' },
    ],
    [
      'on a branch only',
      { branch: 'fast-releases' },
      { kind: 'branch', chip: 'fast-releases', sentence: 'On fast-releases, not in main yet' },
    ],
    [
      'on no branch and not in the base',
      {},
      { kind: 'loose', chip: 'Not in main', sentence: 'On no branch, not in main' },
    ],
  ])('%s', (_, location, place) => {
    expect(workPlaceOf(task(location))).toEqual(place);
  });
});
