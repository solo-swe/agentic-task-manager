import type { TaskLink, TaskView } from '$generated/api';
import { browserFetch, taskUrl, type Fetch } from './api/http';
import type { Collection } from './collections';
import type { Task } from './types';

/** A task as the details show it: as stored, with what atm derives for it beside its fields, and the tasks it links
 * by ID */
export interface DetailContent {
  task: Task;
  linked: ReadonlyMap<string, TaskLink>;
}

interface KnownDetail {
  etag: string;
  content: DetailContent;
}

const KNOWN_MAX = 32;
const known = new Map<string, KnownDetail>();

function remember(url: string, etag: string | null, content: DetailContent) {
  known.delete(url);
  if (!etag) return;
  known.set(url, { etag, content });
  if (known.size > KNOWN_MAX) known.delete(known.keys().next().value!);
}

/** atm's details of the task `key` names in `project` (its inbox's item, with `collection` inbox); null when it names
 * none. A task asked before is asked with its ETag, and atm's "unchanged" answers with what it said then. */
export async function loadTaskDetail(
  project: string,
  key: string,
  collection: Collection = 'tasks',
  fetchFn: Fetch = browserFetch,
): Promise<DetailContent | null> {
  const url = taskUrl(project, key, collection);
  const before = known.get(url);
  const init: RequestInit = before
    ? { cache: 'no-store', headers: { 'If-None-Match': before.etag } }
    : { cache: 'no-store' };
  const resp = await fetchFn(url, init);
  if (resp.status === 304 && before) return before.content;
  if (resp.status === 404) {
    known.delete(url);
    return null;
  }
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  const content = shownOf((await resp.json()) as TaskView);
  remember(url, resp.headers.get('ETag'), content);
  return content;
}

/** An answer as the details read it. The page reads a task more narrowly than atm types it (lib/types.ts). */
export function shownOf(view: TaskView): DetailContent {
  return {
    task: { ...view.task, derived: view.derived } as unknown as Task,
    linked: linkedOf(view.derived.linked),
  };
}

/** The tasks a view links (`derived.linked`), by ID */
export function linkedOf(linked: readonly TaskLink[] | undefined): ReadonlyMap<string, TaskLink> {
  return new Map((linked ?? []).map((l) => [l.id, l]));
}
