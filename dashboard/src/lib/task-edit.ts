// The details' Edit mode (docs/inbox-as-tasks-design.md §5, ATM-1171): a task's definition as a draft the form edits,
// and the edit atm takes (`PATCH …/tasks/<key>`), what `atm task edit` takes: the fields the draft changed, and for a
// list what to add and what to take away, worked out against what the form showed, so an edit never takes away what
// someone else added meanwhile (CR-527). Who may edit, and when, is the collection's policy, which atm keeps; the page
// only leaves out what it would refuse.
import { taskKind } from './vocab';
import type { Task } from './types';

/** The collections of a project's task store (ADR-019) */
export type Collection = 'tasks' | 'inbox';

/** What the Edit mode's fields hold: the lists as text, labels on one line, the others one entry a line */
export interface TaskDraft {
  name: string;
  description: string;
  type: string;
  priority: string;
  labels: string;
  dependencies: string;
  related: string;
  files: string;
}

/** What atm takes: a field left out stays as it is; a list's entries to add and to take away */
export interface TaskEditRequest {
  name?: string;
  description?: string;
  type?: string;
  priority?: string;
  add_labels?: string[];
  remove_labels?: string[];
  add_dependencies?: string[];
  remove_dependencies?: string[];
  add_related?: string[];
  remove_related?: string[];
  add_files?: string[];
  remove_files?: string[];
}

/** The lists the draft edits, each as atm's request names its entries to add and to take away */
const LISTS = [
  ['labels', splitLabels],
  ['dependencies', splitLines],
  ['related', splitLines],
  ['files', splitLines],
] as const;

/** The collection a project's tasks are of, as their file's `meta.collection` names it: the tasks unless it says inbox */
export function collectionOf(meta: object | undefined): Collection {
  return (meta as { collection?: unknown } | undefined)?.collection === 'inbox' ? 'inbox' : 'tasks';
}

/** Whether the collection's tasks have a type and a priority (the inbox's items haven't) */
export const hasTypes = (collection: Collection) => collection === 'tasks';

/** Whether the page offers to edit `task`: never an archived one (atm edits the working tasks), nor an inbox item
 * once it is decided (the policy's: edited only while open) */
export function editable(task: Task, archived: boolean, collection: Collection): boolean {
  if (archived) return false;
  if (collection === 'inbox') {
    const kind = taskKind(task);
    return kind !== 'done' && kind !== 'skipped';
  }
  return true;
}

/** Labels as typed: separated by commas, each trimmed, none empty, each once */
export function splitLabels(text: string): string[] {
  return unique(text.split(','));
}

/** One entry a line, each trimmed, none empty, each once */
export function splitLines(text: string): string[] {
  return unique(text.split('\n'));
}

function unique(parts: string[]): string[] {
  return [...new Set(parts.map((p) => p.trim()).filter(Boolean))];
}

/** `task`'s definition as the form shows it: its tasks by the name the page shows (`refLabel`: a key) */
export function draftOf(task: Task, refLabel: (id: string) => string): TaskDraft {
  return {
    name: task.name ?? '',
    description: task.description ?? '',
    type: task.type ?? '',
    priority: task.priority ?? '',
    labels: (task.labels ?? []).join(', '),
    dependencies: (task.dependencies ?? []).map(refLabel).join('\n'),
    related: (task.related ?? []).map(refLabel).join('\n'),
    files: (task.files ?? []).join('\n'),
  };
}

/** The edit that makes the task what `draft` says, against the draft it started from (`before`): only what changed,
 * each list as what to add and what to take away (its order isn't an edit); the type and priority only where the
 * collection has them */
export function requestOf(before: TaskDraft, draft: TaskDraft, collection: Collection): TaskEditRequest {
  const request: Record<string, string | string[]> = {};
  if (draft.name.trim() !== before.name.trim()) request.name = draft.name.trim();
  if (draft.description !== before.description) request.description = draft.description;
  if (hasTypes(collection)) {
    if (draft.type && draft.type !== before.type) request.type = draft.type;
    if (draft.priority && draft.priority !== before.priority) request.priority = draft.priority;
  }
  for (const [field, split] of LISTS) {
    const [wanted, shown] = [split(draft[field]), split(before[field])];
    const added = wanted.filter((entry) => !shown.includes(entry));
    const removed = shown.filter((entry) => !wanted.includes(entry));
    if (added.length) request[`add_${field}`] = added;
    if (removed.length) request[`remove_${field}`] = removed;
  }
  return request as TaskEditRequest;
}

/** Whether the request changes nothing */
export const isEmpty = (request: TaskEditRequest) => Object.keys(request).length === 0;

/** Why the draft can't be saved as it is, or null: a task has a name */
export function draftProblem(draft: TaskDraft): string | null {
  return draft.name.trim() ? null : 'A task needs a name.';
}
