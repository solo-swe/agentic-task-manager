// The dependency graph's own read (ATM-1224): each task's node as atm serves it, what the graph and its filters read of
// the task's view and nothing more, rather than every task loaded into the page. The page's search and filters run
// on the nodes as they run on tasks: a node reads as a task holding only those fields.
import type { GraphNode, TaskGraph } from '$generated/api';
import { browserFetch, graphUrl, type Fetch } from '../api/http';
import type { Task } from '../types';

/** atm's graph of `project`'s tasks */
export async function loadTaskGraph(project: string, fetchFn: Fetch = browserFetch): Promise<TaskGraph> {
  const resp = await fetchFn(graphUrl(project), { cache: 'no-store' });
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return (await resp.json()) as TaskGraph;
}

/** A node as a task: its fields where a task keeps them, what atm derives for it under `derived` */
export function nodeTask(node: GraphNode, archived: boolean): Task {
  return {
    id: node.id,
    ...(node.key ? { key: node.key } : {}),
    name: node.name,
    type: node.type,
    status: node.status,
    labels: node.labels,
    components: node.components,
    ...(node.agent ? { started_by: node.agent } : {}),
    dependencies: node.dependencies,
    derived: {
      kind: node.kind,
      priority: node.priority,
      sprint: node.sprint,
      effective_release: node.release,
      stage: node.stage,
      archived,
    },
  } as unknown as Task;
}

/** The graph's tasks: the working ones, and the archive's too `withArchive` ("Include archived"); none before it
 * comes */
export function graphTasks(graph: TaskGraph | null, withArchive: boolean): Task[] {
  if (!graph) return [];
  const working = graph.working.map((n) => nodeTask(n, false));
  return withArchive ? [...working, ...graph.archived.map((n) => nodeTask(n, true))] : working;
}
