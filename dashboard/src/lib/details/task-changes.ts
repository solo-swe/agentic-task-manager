// A task's history and undo in its details (ATM-1246): atm's revisions of it, where its store keeps them (sidedb), and
// what an undo and a redo of it would do now, from the user's own undo list (ATM-1244). Asked again with each change
// atm tells of, as the details' task is.
import type { ChangeKind, TaskChangesAnswer } from '$generated/api';
import { browserFetch, taskChangesUrl, type Fetch } from '../api/http';
import type { Collection } from '../collections';

/** atm's answer for the task `key` names in `project`; null when it names no working task */
export async function loadTaskChanges(
  project: string,
  key: string,
  collection: Collection = 'tasks',
  fetchFn: Fetch = browserFetch,
): Promise<TaskChangesAnswer | null> {
  const resp = await fetchFn(taskChangesUrl(project, key, collection), { cache: 'no-store' });
  if (resp.status === 404) return null;
  if (!resp.ok) throw new Error('HTTP ' + resp.status);
  return (await resp.json()) as TaskChangesAnswer;
}

/** A change as its button names it: "edit", or the status command's name ("start", "skip") */
export function changeName(change: ChangeKind): string {
  return change.kind === 'edit' ? 'edit' : change.command;
}
