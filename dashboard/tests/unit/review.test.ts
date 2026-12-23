import { describe, expect, it } from 'vitest';
import { effectiveReview } from '../../src/lib/review';
import type { Task } from '../../src/lib/types';
import { derived as facts } from './views';

const t = (id: string, status: string, extra: Partial<Task> = {}): Task => ({
  id,
  name: id,
  phase: 0,
  type: 'feature',
  description: '',
  status,
  ...extra,
});

describe('effectiveReview (SR-2.6): atm’s to say, for every task (T-371, T-387)', () => {
  const derived = facts({ kind: 'todo', ready: true, priority: 'P2' });

  it('the mode atm worked out (its own, else its component’s, else the project’s), not the dashboard’s reading', () => {
    // atm says batch; the task's own field would say blocker
    const task = t('a', 'todo', { review: 'blocker', derived: { ...derived, effective_review: 'batch' } });
    expect(effectiveReview(task)).toBe('batch');
  });

  it('atm’s default, async, without atm’s values, or with one that isn’t a mode (ATM-1097)', () => {
    expect(effectiveReview(t('a', 'todo', { review: 'blocker' }))).toBe('async');
    const unknownMode = { ...derived, effective_review: 'whatever' } as unknown as Task['derived'];
    expect(effectiveReview(t('a', 'todo', { derived: unknownMode }))).toBe('async');
  });

  it('none when atm says so: a project, component or task that wants no review', () => {
    expect(effectiveReview(t('a', 'todo', { derived: { ...derived, effective_review: 'none' } }))).toBe('none');
  });
});
