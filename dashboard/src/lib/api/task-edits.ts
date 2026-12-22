// A task's definition edited from its details (docs/inbox-as-tasks-design.md §5, ATM-1171): `PATCH …/tasks/<key>` in
// the browser, the app's `edit_task` in the app, as the user, only on the user's action.
import { send, type ChangeResult } from './review-changes';
import type { EditForm } from '../task-edit';

/** The task `key` (its key, or its ID before task keys) of `project` edited as `form` says */
export function editTask(project: string, key: string, form: EditForm): Promise<ChangeResult> {
  return send(project, {
    method: 'PATCH',
    area: 'tasks',
    resource: `/${encodeURIComponent(key)}`,
    body: form,
    command: 'edit_task',
    args: { key, form },
  });
}
