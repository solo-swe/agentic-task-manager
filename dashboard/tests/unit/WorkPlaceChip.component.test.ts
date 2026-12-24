import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { DerivedFacts } from '$generated/api';
import type { Task } from '../../src/lib/types';
import WorkPlaceChip from '../../src/lib/ui/WorkPlaceChip.svelte';

// Where a task's work is, on its card (ATM-1217): the sentence in its title; "In main" left out beside the stage
// chip's Merged, which says it already

function task(derived: Partial<DerivedFacts>): Task {
  return { id: 'T-1', name: 'One', status: 'done', derived } as unknown as Task;
}
const location = { commit: 'abc1234', base: 'main', in_base: false };
const chip = (container: HTMLElement) => container.querySelector('.work-place-chip') as HTMLElement | null;

describe('WorkPlaceChip', () => {
  it('a branch: its name, the sentence in its title', () => {
    const { container } = render(WorkPlaceChip, {
      task: task({ commit_location: { ...location, branch: 'fast-releases' } }),
    });
    const c = chip(container)!;
    expect([c.textContent, c.dataset.place, c.title]).toEqual([
      'fast-releases',
      'branch',
      'On fast-releases, not in main yet',
    ]);
  });

  it('a release, even beside Merged', () => {
    const { container } = render(WorkPlaceChip, {
      task: task({ stage: 'merged', commit_location: { ...location, in_base: true, release: 'v1.0.0' } }),
    });
    expect(chip(container)!.textContent).toBe('v1.0.0');
  });

  it('in the base: shown, unless the stage already says Merged', () => {
    const merged = { ...location, in_base: true };
    expect(chip(render(WorkPlaceChip, { task: task({ commit_location: merged }) }).container)!.textContent).toBe(
      'In main',
    );
    expect(
      chip(render(WorkPlaceChip, { task: task({ stage: 'merged', commit_location: merged }) }).container),
    ).toBeNull();
  });

  it('nothing without a placed commit', () => {
    expect(chip(render(WorkPlaceChip, { task: task({}) }).container)).toBeNull();
  });
});
