// One task's details (ATM-1222): the details panel and a task's page read their task from atm by its key, with what
// they show of the tasks it links, rather than from every task loaded into the page. Asked again with each change atm
// tells of, so what it shows follows the task.
import type { TaskLink, TaskDetail } from '$generated/api';
import { browserFetch, taskUrl, type Fetch } from './api/http';
import type { Collection } from './collections';
import type { Task } from './types';

/** A task as the details show it: as stored, with what atm derives for it beside its fields, and the tasks it links
 * by ID */
export interface DetailContent {
  task: Task;
  linked: ReadonlyMap<string, TaskLink>;
}

/** atm's details of the task `key` names in `project` (its inbox's item, with `collection` inbox); null when it names
 * none */
export async function loadTaskDetail(
  project: string,
  key: string,
  collection: Collection = 'tasks',
  fetchFn: Fetch = browserFetch,
): Promise<DetailContent | null> {
  const resp = await fetchFn(taskUrl(project, key, collection), { cache: 'no-store' });
  if (resp.status === 404) return null;
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return shownOf((await resp.json()) as TaskDetail);
}

/** An answer as the details read it. The page reads a task more narrowly than atm types it (lib/types.ts). */
export function shownOf(detail: TaskDetail): DetailContent {
  return {
    task: { ...detail.task.task, derived: detail.task.derived } as unknown as Task,
    linked: new Map(detail.linked.map((l) => [l.id, l])),
  };
}
