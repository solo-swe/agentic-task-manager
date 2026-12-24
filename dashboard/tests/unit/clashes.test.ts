import { describe, expect, it, vi } from 'vitest';
import type { FieldClash, ProjectClashes } from '$generated/api';
import { clashesOf, loadClashes, valueText } from '../../src/lib/clashes';

// A project's clashes (lib/clashes.ts, ATM-1233): atm's route, faked by the fetch given, and how a value reads
const clash = (id: string, task: string): FieldClash => ({ id, task, field: 'name', kept: 'kept', sides: [] });
const answer: ProjectClashes = { clashes: [clash('c1', 'T-1'), clash('c2', 'T-2'), clash('c3', 'T-1')] };

describe('loadClashes', () => {
  it('asks the clashes route, not cached', async () => {
    const fetchFn = vi.fn(async () => new Response(JSON.stringify(answer)));
    expect(await loadClashes('p1', fetchFn)).toEqual(answer);
    const [url, init] = fetchFn.mock.calls[0] as unknown as [string, RequestInit];
    expect(String(url)).toMatch(/\/projects\/p1\/clashes$/);
    expect(init).toEqual({ cache: 'no-store' });
  });

  it('a failed answer is an error', async () => {
    await expect(loadClashes('p1', async () => new Response('', { status: 500 }))).rejects.toThrow('HTTP 500');
  });
});

describe('clashesOf', () => {
  it('the task’s alone, in their order; none for a task without', () => {
    expect(clashesOf(answer.clashes, 'T-1').map((c) => c.id)).toEqual(['c1', 'c3']);
    expect(clashesOf(answer.clashes, 'T-9')).toEqual([]);
  });
});

describe('valueText', () => {
  it.each([
    ['text', 'text'],
    [3, '3'],
    [1.5, '1.5'],
    [true, 'true'],
    [['a', 1], '["a",1]'],
    [{ k: 'v' }, '{"k":"v"}'],
    [null, '(none)'],
    [undefined, '(none)'],
  ])('%j reads as %s', (value, text) => {
    expect(valueText(value as never)).toBe(text);
  });
});
