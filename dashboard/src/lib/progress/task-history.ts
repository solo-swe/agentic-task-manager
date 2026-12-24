// The progress tab's and the activity chart's own read (ATM-1232): each task as atm serves it for them, its graph node
// with its times, review rounds, blocks, work, who finished it and how it ended, rather than every task loaded into the
// page (and its archive). The charts, the search and the filters read a node as a task holding only those fields.
import type { HistoryNode, TaskHistory } from '$generated/api';
import { browserFetch, historyUrl, type Fetch } from '../api/http';
import { nodeTask } from '../graph/task-graph';
import type { Task } from '../types';

/** atm's history of `project`'s tasks */
export async function loadTaskHistory(project: string, fetchFn: Fetch = browserFetch): Promise<TaskHistory> {
  const resp = await fetchFn(historyUrl(project), { cache: 'no-store' });
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return (await resp.json()) as TaskHistory;
}

/** A history node as a task: its node's fields, its times and histories where a task keeps them, what atm derives
 * for it under `derived` */
export function historyTask(node: HistoryNode, archived: boolean): Task {
  const task = nodeTask(node, archived);
  const kept = Object.fromEntries(
    (
      [
        'created_at',
        'updated_at',
        'started_at',
        'review_requested_at',
        'blocked_at',
        'completed_at',
        'skipped_at',
        'waiting_on',
        'completed_by',
        'reviews',
        'blocks',
      ] as const
    )
      .filter((field) => node[field] !== undefined && node[field] !== null)
      .map((field) => [field, node[field]]),
  );
  return {
    ...task,
    ...kept,
    ...(node.with_user ? { with: 'user' } : {}),
    derived: {
      ...task.derived,
      ...(node.work ? { work: node.work } : {}),
      ...(node.resolution ? { resolution: node.resolution } : {}),
      agent_work: node.agent_work,
    },
  } as Task;
}

/** The working tasks, and the archive's too `withArchive`; none before the history comes */
export function historyTasks(history: TaskHistory | null, withArchive: boolean): Task[] {
  if (!history) return [];
  const working = history.working.map((n) => historyTask(n, false));
  return withArchive ? [...working, ...history.archived.map((n) => historyTask(n, true))] : working;
}
