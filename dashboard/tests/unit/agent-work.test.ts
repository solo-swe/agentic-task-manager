import { describe, expect, it, vi } from 'vitest';
import type { AgentWork, WorkNode } from '$generated/api';
import { approvedBy } from '../../src/lib/actors';
import { agentTimeline } from '../../src/lib/agents';
import { loadAgentWork, workTask, workTasks } from '../../src/lib/agents/agent-work';
import { taskKind } from '../../src/lib/vocab';
import { startedBy, workSpans } from '../../src/lib/work';

// The Agents tab's own read (lib/agents/agent-work.ts, ATM-1231): atm's work nodes as the tasks the timeline and the
// filters read; the route is the http module's, faked by the fetch given
const span = (from: string, to: string, by?: string) => ({ from, to, ...(by ? { by } : {}) });
const node = (id: string, fields: Partial<WorkNode> = {}): WorkNode => ({
  id,
  name: `Task ${id}`,
  priority: 'P2',
  labels: [],
  components: [],
  dependencies: [],
  work: { minutes: 30, live: false, spans: [span('2026-01-01T10:00:00Z', '2026-01-01T10:30:00Z', 'claude:a')] },
  ...fields,
});
const work: AgentWork = {
  working: [
    node('T-1', {
      key: 'ATM-1',
      type: 'feature',
      status: 'done',
      kind: 'done',
      agent: 'claude:a',
      completed_by: 'hakan',
    }),
    node('T-2', { status: 'doing', kind: 'active', agent: 'claude:b', work: { minutes: 5, live: true, spans: [] } }),
  ],
  archived: [node('T-0', { status: 'done', kind: 'done' })],
};

describe('loadAgentWork', () => {
  it('asks the work route, not cached', async () => {
    const fetchFn = vi.fn(async () => new Response(JSON.stringify(work)));
    expect(await loadAgentWork('p1', fetchFn)).toEqual(work);
    const [url, init] = fetchFn.mock.calls[0] as unknown as [string, RequestInit];
    expect(String(url)).toMatch(/\/projects\/p1\/work$/);
    expect(init).toEqual({ cache: 'no-store' });
  });

  it('a failed answer is an error', async () => {
    await expect(loadAgentWork('p1', async () => new Response('', { status: 500 }))).rejects.toThrow('HTTP 500');
  });
});

describe('workTask', () => {
  it('reads as a task to every helper the timeline uses: its work, who started and who finished it', () => {
    const t = workTask(work.working[0], false);
    expect([t.id, t.key, t.type]).toEqual(['T-1', 'ATM-1', 'feature']);
    expect(taskKind(t)).toBe('done');
    expect(startedBy(t)).toBe('claude:a');
    expect(approvedBy(t)).toBe('hakan');
    expect(workSpans(t, 0)).toEqual([
      { start: Date.parse('2026-01-01T10:00:00Z'), end: Date.parse('2026-01-01T10:30:00Z'), by: 'claude:a' },
    ]);
    expect(t.derived?.archived).toBe(false);
    // Nobody finished it: no approval
    expect(approvedBy(workTask(work.working[1], true))).toBeUndefined();
  });

  it('the timeline draws a lane per agent from them', () => {
    const timeline = agentTimeline(workTasks(work, false), new Map(), Date.parse('2026-01-02T00:00:00Z'));
    expect(timeline?.lanes.map((l) => [l.agent, l.done])).toEqual([['claude:a', 1]]);
  });
});

describe('workTasks', () => {
  it('the working nodes; with the archive, its nodes after them; none before the work comes', () => {
    expect(workTasks(work, false).map((t) => t.id)).toEqual(['T-1', 'T-2']);
    expect(workTasks(work, true).map((t) => t.id)).toEqual(['T-1', 'T-2', 'T-0']);
    expect(workTasks(null, true)).toEqual([]);
  });
});
