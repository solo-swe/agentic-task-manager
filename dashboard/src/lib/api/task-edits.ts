// A project's tasks changed from the page, as the user, only on the user's action: an inbox item added
// (`POST …/tasks`, ATM-1182), the app's `add_task`; a task's definition from the Edit mode
// (docs/inbox-as-tasks-design.md §5, ATM-1171), `PATCH …/tasks/<key>` in the browser, the app's `edit_task` in the
// app; an inbox item discarded or restored (`PUT …/tasks/<key>/status`, ATM-1182), the app's `move_task_status`; and
// its conversation (§4.1, ATM-1172), `POST …/tasks/<key>/comments` and a thread's resolution, the app's
// `comment_on_task` and `resolve_task_thread`; and its last change undone or made again (`POST …/tasks/<key>/undo` and
// `…/redo`, ATM-1246), the app's `undo_task` and `redo_task`. atm decides who may do each (a person adds to the inbox
// and restores).
// The requests are atm's own types (ATM-1195), written from atm-lib's by `cargo make types`.
import type { ClashSettlement, CommentRequest, NewTask, StatusMove, TaskEditRequest } from '$generated/api';
import { send, type ChangeResult } from './review-changes';

const task = (key: string) => `/${encodeURIComponent(key)}`;

/** An item added to the project's inbox, its text */
export function addInboxItem(project: string, text: string): Promise<ChangeResult> {
  const added: NewTask = { collection: 'inbox', text };
  return send(project, {
    method: 'POST',
    area: 'tasks',
    resource: '',
    body: added,
    command: 'add_task',
    args: { task: added },
  });
}

/** Inbox item `key` (its key, `ATM-IN-3`) moved as `move` says: discarded, saying why, or back to created (atm refuses
 * a discard without a reason and a restore with one) */
export function moveItem(project: string, key: string, move: StatusMove): Promise<ChangeResult> {
  return send(project, {
    method: 'PUT',
    area: 'tasks',
    resource: `${task(key)}/status`,
    body: move,
    command: 'move_task_status',
    args: { key, status: move },
  });
}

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

/** Task `key`'s last change taken back (`undo`) or its last undone change made again (`redo`), from the user's undo
 * list, through atm's rules (ATM-1246); answered with the task and which change it was */
export function undoTask(project: string, key: string, way: 'undo' | 'redo'): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    area: 'tasks',
    resource: `${task(key)}/${way}`,
    body: {},
    command: way === 'undo' ? 'undo_task' : 'redo_task',
    args: { key },
  });
}

/** A comment written in task `key`'s conversation: a thread started, or a reply in thread `reply_to`; `issue` ticks it
 * (true), unticks it (false), or says nothing */
export function commentOnTask(project: string, key: string, comment: CommentRequest): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    area: 'tasks',
    resource: `${task(key)}/comments`,
    body: comment,
    command: 'comment_on_task',
    args: { key, comment },
  });
}

/** A clash settled (ATM-1219): its field takes the value, or is unset without one; answered with the clashes left */
export function settleClash(project: string, settlement: ClashSettlement): Promise<ChangeResult> {
  return send(project, {
    method: 'POST',
    area: 'settlements',
    resource: '',
    body: settlement,
    command: 'settle_clash',
    args: { settlement },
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
