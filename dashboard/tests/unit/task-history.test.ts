import { describe, expect, it, vi } from 'vitest';
import type { HistoryNode, TaskHistory } from '$generated/api';
import { historyTask, historyTasks, loadTaskHistory } from '../../src/lib/progress/task-history';
import { taskKind } from '../../src/lib/vocab';
import { isDone, withYou, workMinutes } from '../../src/lib/work';

// The progress tab's and the activity chart's own read (lib/progress/task-history.ts, ATM-1232): atm's history nodes
// as the tasks the charts and filters read; the route is the http module's, faked by the fetch given
const node = (id: string, fields: Partial<HistoryNode> = {}): HistoryNode => ({
  id,
  name: `Task ${id}`,
  priority: 'P2',
  labels: [],
  components: [],
  dependencies: [],
  with_user: false,
  agent_work: true,
  reviews: [],
  blocks: [],
  ...fields,
});
const history: TaskHistory = {
  working: [
    node('T-1', {
      status: 'done',
      kind: 'done',
      created_at: '2026-01-01T09:00:00Z',
      started_at: '2026-01-01T10:00:00Z',
      completed_at: '2026-01-01T10:30:00Z',
      completed_by: 'hakan',
      with_user: true,
      resolution: 'done',
      work: { minutes: 30, live: false, spans: [] },
      reviews: [{ from: '2026-01-01T10:20:00Z', to: '2026-01-01T10:25:00Z' } as never],
    }),
    node('T-2', { status: 'todo', kind: 'todo', created_at: '2026-01-02T09:00:00Z' }),
  ],
  archived: [node('T-0', { status: 'skipped', kind: 'skipped', skipped_at: '2025-12-01T10:00:00Z' })],
};

describe('loadTaskHistory', () => {
  it('asks the history route, not cached', async () => {
    const fetchFn = vi.fn(async () => new Response(JSON.stringify(history)));
    expect(await loadTaskHistory('p1', fetchFn)).toEqual(history);
    const [url, init] = fetchFn.mock.calls[0] as unknown as [string, RequestInit];
    expect(String(url)).toMatch(/\/projects\/p1\/history$/);
    expect(init).toEqual({ cache: 'no-store' });
  });

  it('a failed answer is an error', async () => {
    await expect(loadTaskHistory('p1', async () => new Response('', { status: 500 }))).rejects.toThrow('HTTP 500');
  });
});

describe('historyTask', () => {
  it('reads as a task to every helper the charts use: its times, rounds, work, who finished it, with you', () => {
    const t = historyTask(history.working[0], false);
    expect([t.created_at, t.started_at, t.completed_at, t.completed_by]).toEqual([
      '2026-01-01T09:00:00Z',
      '2026-01-01T10:00:00Z',
      '2026-01-01T10:30:00Z',
      'hakan',
    ]);
    expect(taskKind(t)).toBe('done');
    expect(isDone(t)).toBe(true);
    expect(withYou(t)).toBe(true);
    expect(workMinutes(t, 0)).toBe(30);
    expect(t.reviews).toHaveLength(1);
    expect(t.derived?.resolution).toBe('done');
    expect(t.derived?.agent_work).toBe(true);
    // What it hasn't is left out
    const bare = historyTask(history.working[1], true);
    expect([bare.started_at, bare.completed_by, bare.with, bare.derived?.work]).toEqual([
      undefined,
      undefined,
      undefined,
      undefined,
    ]);
    expect(bare.derived?.archived).toBe(true);
  });
});

describe('historyTasks', () => {
  it('the working tasks; with the archive, its tasks after them; none before the history comes', () => {
    expect(historyTasks(history, false).map((t) => t.id)).toEqual(['T-1', 'T-2']);
    expect(historyTasks(history, true).map((t) => t.id)).toEqual(['T-1', 'T-2', 'T-0']);
    expect(historyTasks(null, true)).toEqual([]);
  });
});
