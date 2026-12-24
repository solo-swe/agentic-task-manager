import { render } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import BranchChip from '../../src/lib/ui/BranchChip.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { DerivedFacts } from '$generated/api';
import type { Task } from '../../src/lib/types';
import standard from '../fixtures/standard.json';
import { loadIntoDashboard } from './components.helpers';

const task = (derived?: Partial<DerivedFacts>): Task => ({
  ...(dashboard.taskMap.get('T-001') as Task),
  ...(derived ? { derived: derived as DerivedFacts } : {}),
});

describe('BranchChip (T-179)', () => {
  beforeEach(() => {
    loadIntoDashboard(standard);
    dashboard.branches = new Map();
  });

  it('a task from a linked worktree, as atm’s view says (ATM-1242): its branch', () => {
    const { container } = render(BranchChip, { task: task({ from_worktree: 'agent-2' }) });
    expect(container.querySelector('.branch-chip')).toHaveTextContent('agent-2');
    expect(container.querySelector('.branch-chip')).toHaveAttribute('data-branch', 'agent-2');
  });

  it('a task the loaded tasks merged from a linked worktree: its branch', () => {
    dashboard.branches = new Map([['T-001', 'agent-3']]);
    const { container } = render(BranchChip, { task: task() });
    expect(container.querySelector('.branch-chip')).toHaveTextContent('agent-3');
  });

  it('a task from the main worktree: nothing', () => {
    const { container } = render(BranchChip, { task: task({}) });
    expect(container.querySelector('.branch-chip')).toBeNull();
  });
});
