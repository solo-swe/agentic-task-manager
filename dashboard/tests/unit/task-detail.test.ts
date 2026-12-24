import { describe, expect, it, vi } from 'vitest';
import type { TaskView } from '$generated/api';
import { linkedOf, loadTaskDetail, shownOf } from '../../src/lib/task-detail';
import { derived } from './views';

// One task's details as atm answers them (lib/task-detail.ts, ATM-1222): its view, the tasks it links in it
// (ATM-1239); the route is the http module's, faked by the fetch given
const linked = [
  { id: 'T-2', key: 'ATM-2', name: 'Two', status: 'done', kind: 'done', archived: true },
  { id: 'T-3', name: 'Three', archived: false },
];
const view = {
  task: { id: 'T-1', name: 'One', status: 'todo' },
  derived: { ...derived({ kind: 'todo' }), linked },
} as unknown as TaskView;

describe('loadTaskDetail', () => {
  it('asks the task’s route by its key, not cached, the inbox’s with its collection', async () => {
    const fetchFn = vi.fn(async () => new Response(JSON.stringify(view)));
    expect((await loadTaskDetail('p1', 'ATM-1', 'tasks', fetchFn))?.task.name).toBe('One');
    await loadTaskDetail('p1', 'IN 2/x', 'inbox', fetchFn);
    const asked = fetchFn.mock.calls.map((call: unknown[]) => [String(call[0]), call[1]]);
    expect(asked[0][0]).toMatch(/\/projects\/p1\/tasks\/ATM-1$/);
    expect(asked[1][0]).toMatch(/\/projects\/p1\/tasks\/IN%202%2Fx\?collection=inbox$/);
    expect(asked[0][1]).toEqual({ cache: 'no-store' });
  });

  it('a key that names no task is none; another failure an error', async () => {
    expect(await loadTaskDetail('p1', 'ATM-9', 'tasks', async () => new Response('', { status: 404 }))).toBeNull();
    await expect(loadTaskDetail('p1', 'ATM-1', 'tasks', async () => new Response('', { status: 500 }))).rejects.toThrow(
      'HTTP 500',
    );
  });
});

describe('shownOf and linkedOf', () => {
  it('the task with what atm derives beside its fields, and the tasks it links by ID', () => {
    const shown = shownOf(view);
    expect(shown.task).toEqual({ id: 'T-1', name: 'One', status: 'todo', derived: view.derived });
    expect([...shown.linked.keys()]).toEqual(['T-2', 'T-3']);
    expect(shown.linked.get('T-2')?.archived).toBe(true);
  });

  it('a view that links nothing (its `linked` left out) links none', () => {
    expect(linkedOf(undefined).size).toBe(0);
    expect(linkedOf([]).size).toBe(0);
  });
});
