import { describe, expect, it, vi } from 'vitest';
import { changeName, loadTaskChanges } from '../../src/lib/details/task-changes';

// A task's history and undo list as the details read them (lib/details/task-changes.ts, ATM-1246): atm's answer from
// its route, the fetch faked
const answer = { history: null, undo: { kind: 'edit' }, redo: null };

function fetchAnswering(status: number, body: unknown = answer) {
  return vi.fn<typeof fetch>(async () => new Response(JSON.stringify(body), { status }));
}

describe('loadTaskChanges', () => {
  it('asks the task’s changes route, the inbox’s with its collection, and answers atm’s answer', async () => {
    const fetchFn = fetchAnswering(200);
    expect(await loadTaskChanges('p1', 'ATM 3', 'tasks', fetchFn)).toEqual(answer);
    await loadTaskChanges('p1', 'IN-1', 'inbox', fetchFn);
    expect(String(fetchFn.mock.calls[0][0])).toMatch(/\/projects\/p1\/tasks\/ATM%203\/changes$/);
    expect(String(fetchFn.mock.calls[1][0])).toMatch(/\/tasks\/IN-1\/changes\?collection=inbox$/);
  });

  it('is none for a key that names no working task, and an error for any other failure', async () => {
    expect(await loadTaskChanges('p1', 'ATM-9', 'tasks', fetchAnswering(404))).toBeNull();
    await expect(loadTaskChanges('p1', 'ATM-1', 'tasks', fetchAnswering(500))).rejects.toThrow('HTTP 500');
  });
});

describe('changeName', () => {
  it('names an edit, and a status change by its command', () => {
    expect(changeName({ kind: 'edit' })).toBe('edit');
    expect(changeName({ kind: 'status', command: 'start' })).toBe('start');
  });
});
