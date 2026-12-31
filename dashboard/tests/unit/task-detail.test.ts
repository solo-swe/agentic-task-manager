import { describe, expect, it, vi } from 'vitest';
import type { TaskView } from '$generated/api';
import { linkedOf, loadTaskDetail, shownOf } from '../../src/lib/task-detail';
import { derived } from './views';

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

  it('a task asked again is asked with its ETag, and unchanged is what atm said before', async () => {
    const fetchFn = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) =>
      new Headers(init?.headers).get('If-None-Match') === '"v1"'
        ? new Response(null, { status: 304 })
        : new Response(JSON.stringify(view), { headers: { ETag: '"v1"' } }),
    );
    const first = await loadTaskDetail('tagged', 'ATM-1', 'tasks', fetchFn);
    const again = await loadTaskDetail('tagged', 'ATM-1', 'tasks', fetchFn);
    expect(again).toBe(first);
    expect(new Headers(fetchFn.mock.calls[1][1]?.headers).get('If-None-Match')).toBe('"v1"');
    await loadTaskDetail('tagged', 'ATM-2', 'tasks', fetchFn);
    expect(new Headers(fetchFn.mock.calls[2][1]?.headers).get('If-None-Match')).toBeNull();
  });

  it('a task refreshed unchanged should be kept over the ones asked less lately', async () => {
    const tagOf = (url: string) => `"${url}"`;
    const fetchFn = vi.fn<typeof fetch>(async (url, init) =>
      new Headers(init?.headers).get('If-None-Match') === tagOf(String(url))
        ? new Response(null, { status: 304 })
        : new Response(JSON.stringify(view), { headers: { ETag: tagOf(String(url)) } }),
    );
    const ask = (key: string) => loadTaskDetail('lru', key, 'tasks', fetchFn);
    const sentTag = () => new Headers(fetchFn.mock.calls.at(-1)?.[1]?.headers).get('If-None-Match');
    await ask('ATM-0');
    for (let n = 1; n < 32; n++) await ask(`ATM-${n}`);
    await ask('ATM-0');
    await ask('ATM-32');
    await ask('ATM-0');
    expect(sentTag()).not.toBeNull();
    await ask('ATM-1');
    expect(sentTag()).toBeNull();
  });

  it('a task gone since it was asked is none, and asked plainly after', async () => {
    let gone = false;
    const fetchFn = vi.fn<typeof fetch>(async () =>
      gone ? new Response('', { status: 404 }) : new Response(JSON.stringify(view), { headers: { ETag: '"v1"' } }),
    );
    await loadTaskDetail('gone', 'ATM-1', 'tasks', fetchFn);
    gone = true;
    expect(await loadTaskDetail('gone', 'ATM-1', 'tasks', fetchFn)).toBeNull();
    await loadTaskDetail('gone', 'ATM-1', 'tasks', fetchFn);
    expect(new Headers(fetchFn.mock.calls[2][1]?.headers).get('If-None-Match')).toBeNull();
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
