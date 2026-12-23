// A task changed from its details, as the user, only on the user's action: its definition from the Edit mode
// (docs/inbox-as-tasks-design.md §5, ATM-1171), `PATCH …/tasks/<key>` in the browser, the app's `edit_task` in the
// app; and its conversation (§4.1, ATM-1172), `POST …/tasks/<key>/comments` and a thread's resolution, the app's
// `comment_on_task` and `resolve_task_thread`.
import { send, type ChangeResult } from './review-changes';
import type { TaskEditRequest } from '../task-edit';

const task = (key: string) => `/${encodeURIComponent(key)}`;

/** The task `key` (its key, or its ID before task keys) of `project` edited as `edit` asks */
export function editTask(project: string, key: string, edit: TaskEditRequest): Promise<ChangeResult> {
  return send(project, {
    method: 'PATCH',
    area: 'tasks',
    resource: task(key),
    body: edit,
    command: 'edit_task',
    args: { key, edit },
  });
}

/** A comment in a task's conversation: a thread started, or a reply in thread `reply_to`; `issue` ticks it (true),
 * unticks it (false), or says nothing */
export interface TaskComment {
  text: string;
  reply_to?: string;
  issue?: boolean;
}

/** A comment written in task `key`'s conversation */
export function commentOnTask(project: string, key: string, comment: TaskComment): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    area: 'tasks',
    resource: `${task(key)}/comments`,
    body: comment,
    command: 'comment_on_task',
    args: { key, comment },
  });
}

/** Task `key`'s open issue, thread `thread`, resolved */
export function resolveThread(project: string, key: string, thread: string): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    area: 'tasks',
    resource: `${task(key)}/comments/${encodeURIComponent(thread)}/resolution`,
    body: {},
    command: 'resolve_task_thread',
    args: { key, thread },
  });
}
