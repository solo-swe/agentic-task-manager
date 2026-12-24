import { describe, expect, it, vi } from 'vitest';
import type { DetailContent } from '../../src/lib/task-detail';
import { TaskCards } from '../../src/lib/task-cards.svelte';
import type { Task } from '../../src/lib/types';
import { DEFAULT_VOCABULARY } from '../../src/lib/vocab';

// What a card tab says of a task (lib/task-cards.svelte.ts, ATM-1239): atm's answer for its reference, asked after
// the render, once per stamp; the details' read is the task-detail module's, faked by the load given
const answer = (name: string, status: string, kind: string): DetailContent => ({
  task: { id: 'T-1', name, status, derived: { kind } } as unknown as Task,
  linked: new Map(),
});
const settle = async () => {
  for (let i = 0; i < 3; i++) await Promise.resolve();
};

describe('TaskCards', () => {
  it('none until atm answers; then its name, kind and label, asked once per stamp', async () => {
    const load = vi.fn(async () => answer('One', 'in_progress', 'active'));
    const cards = new TaskCards(load);
    expect(cards.of('p1', 'P-1', DEFAULT_VOCABULARY, 1)).toBeNull();
    expect(cards.of('p1', 'P-1', DEFAULT_VOCABULARY, 1)).toBeNull();
    await settle();
    expect(cards.of('p1', 'P-1', DEFAULT_VOCABULARY, 1)).toEqual({ name: 'One', kind: 'active', label: 'In Progress' });
    expect(load).toHaveBeenCalledTimes(1);
    expect(load).toHaveBeenCalledWith('p1', 'P-1');
  });

  it('a new stamp asks again, the last answer kept meanwhile', async () => {
    let status = 'todo';
    const load = vi.fn(async () => answer('One', status, status === 'done' ? 'done' : 'todo'));
    const cards = new TaskCards(load);
    cards.of('p1', 'P-1', DEFAULT_VOCABULARY, 1);
    await settle();
    status = 'done';
    expect(cards.of('p1', 'P-1', DEFAULT_VOCABULARY, 2)?.kind).toBe('todo');
    await settle();
    expect(cards.of('p1', 'P-1', DEFAULT_VOCABULARY, 2)?.kind).toBe('done');
    expect(load).toHaveBeenCalledTimes(2);
  });

  it('a reference that names no task is none; a failed read is logged, the card left as it was', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const cards = new TaskCards(async (_p, ref) => {
      if (ref === 'P-9') return null;
      throw new Error('HTTP 500');
    });
    cards.of('p1', 'P-9', DEFAULT_VOCABULARY, 1);
    cards.of('p1', 'P-2', DEFAULT_VOCABULARY, 1);
    await settle();
    expect(cards.of('p1', 'P-9', DEFAULT_VOCABULARY, 1)).toBeNull();
    expect(cards.of('p1', 'P-2', DEFAULT_VOCABULARY, 1)).toBeNull();
    expect(error).toHaveBeenCalledWith('Loading a tab’s task failed:', expect.any(Error));
    error.mockRestore();
  });
});
