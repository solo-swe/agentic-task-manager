import { describe, expect, it, vi } from 'vitest';
import type { GraphNode, TaskGraph } from '$generated/api';
import { filterTasks, emptyFilters } from '../../src/lib/filters';
import { graphTasks, loadTaskGraph, nodeTask } from '../../src/lib/graph/task-graph';
import { effectiveRelease } from '../../src/lib/sprints';
import { stageOf } from '../../src/lib/stages';
import { DEFAULT_VOCABULARY, priorityOf, taskKind } from '../../src/lib/vocab';
import { startedBy } from '../../src/lib/work';

// The graph's own read (lib/graph/task-graph.ts, ATM-1224): atm's nodes as the tasks the graph and its filters read;
// the route is the http module's, faked by the fetch given
const node = (id: string, fields: Partial<GraphNode> = {}): GraphNode => ({
  id,
  name: `Task ${id}`,
  priority: 'P2',
  labels: [],
  components: [],
  dependencies: [],
  ...fields,
});
const graph: TaskGraph = {
  working: [
    node('T-1', {
      key: 'ATM-1',
      type: 'feature',
      status: 'done',
      kind: 'done',
      priority: 'P1',
      sprint: 'S',
      release: '2.0',
      stage: 'done',
      labels: ['ui'],
      components: ['app'],
      agent: 'claude:a',
    }),
    node('T-2', { status: 'todo', kind: 'todo', dependencies: ['T-1'] }),
  ],
  archived: [node('T-0', { status: 'done', kind: 'done' })],
};

describe('loadTaskGraph', () => {
  it('asks the graph route, not cached', async () => {
    const fetchFn = vi.fn(async () => new Response(JSON.stringify(graph)));
    expect(await loadTaskGraph('p1', fetchFn)).toEqual(graph);
    const [url, init] = fetchFn.mock.calls[0] as unknown as [string, RequestInit];
    expect(String(url)).toMatch(/\/projects\/p1\/graph$/);
    expect(init).toEqual({ cache: 'no-store' });
  });

  it('a failed answer is an error', async () => {
    await expect(loadTaskGraph('p1', async () => new Response('', { status: 500 }))).rejects.toThrow('HTTP 500');
  });
});

describe('nodeTask', () => {
  it('reads as a task to every helper the graph and its filters use', () => {
    const t = nodeTask(graph.working[0], false);
    expect([t.id, t.key, t.name, t.type, t.status, t.dependencies]).toEqual([
      'T-1',
      'ATM-1',
      'Task T-1',
      'feature',
      'done',
      [],
    ]);
    expect(taskKind(t)).toBe('done');
    expect(priorityOf(DEFAULT_VOCABULARY, t)).toBe('P1');
    expect(effectiveRelease(t)).toBe('2.0');
    expect(stageOf(t)).toBe('done');
    expect(startedBy(t)).toBe('claude:a');
    expect(t.derived?.sprint).toBe('S');
    expect(t.derived?.archived).toBe(false);
    // None of what isn't served: no key, no agent
    const bare = nodeTask(graph.working[1], true);
    expect(bare.key).toBeUndefined();
    expect(startedBy(bare)).toBeUndefined();
    expect(bare.derived?.archived).toBe(true);
  });

  it('the page’s filters keep what they would of the task', () => {
    const tasks = graphTasks(graph, false);
    const filters = { ...emptyFilters(), label: new Set(['ui']) };
    expect(filterTasks(tasks, filters).map((t) => t.id)).toEqual(['T-1']);
  });
});

describe('graphTasks', () => {
  it('the working nodes; with the archive, its nodes after them; none before the graph comes', () => {
    expect(graphTasks(graph, false).map((t) => t.id)).toEqual(['T-1', 'T-2']);
    expect(graphTasks(graph, true).map((t) => t.id)).toEqual(['T-1', 'T-2', 'T-0']);
    expect(graphTasks(null, true)).toEqual([]);
  });
});
