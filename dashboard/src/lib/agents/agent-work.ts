// The Agents tab's own read (ATM-1231): each task that holds work as atm serves it, its graph node with its work and who
// finished it, rather than every task loaded into the page. The timeline, the search and the filters read a node as a
// task holding only those fields.
import type { AgentWork, WorkNode } from '$generated/api';
import { browserFetch, workUrl, type Fetch } from '../api/http';
import { nodeTask } from '../graph/task-graph';
import type { Task } from '../types';

/** atm's agent work of `project`'s tasks */
export async function loadAgentWork(project: string, fetchFn: Fetch = browserFetch): Promise<AgentWork> {
  const resp = await fetchFn(workUrl(project), { cache: 'no-store' });
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return (await resp.json()) as AgentWork;
}

/** A work node as a task: its node's, with its work under `derived` and who finished it */
export function workTask(node: WorkNode, archived: boolean): Task {
  const task = nodeTask(node, archived);
  return {
    ...task,
    ...(node.completed_by ? { completed_by: node.completed_by } : {}),
    derived: { ...task.derived, work: node.work },
  } as Task;
}

/** The tasks that hold work: the working ones, and the archive's too `withArchive` ("Include archived"); none before
 * it comes */
export function workTasks(work: AgentWork | null, withArchive: boolean): Task[] {
  if (!work) return [];
  const working = work.working.map((n) => workTask(n, false));
  return withArchive ? [...working, ...work.archived.map((n) => workTask(n, true))] : working;
}
