// The details' Edit mode (docs/inbox-as-tasks-design.md §5, ATM-1171): a task's definition as a draft the form edits,
// and the form atm takes (`PATCH …/tasks/<key>`), with only the fields the draft changed, each whole. Who may edit,
// and when, is the collection's policy, which atm keeps; the page only leaves out what it would refuse.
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

/** What atm takes: a field left out stays as it is, a list is the whole list */
export interface EditForm {
  name?: string;
  description?: string;
  type?: string;
  priority?: string;
  labels?: string[];
  dependencies?: string[];
  related?: string[];
  files?: string[];
}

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

const sameList = (a: string[], b: string[]) => a.length === b.length && a.every((x, i) => x === b[i]);

/** The form that makes `task` what `draft` says, against the draft it started from (`before`): only what changed. A
 * list in another order counts as changed; the type and priority only where the collection has them */
export function formOf(before: TaskDraft, draft: TaskDraft, collection: Collection): EditForm {
  const form: EditForm = {};
  if (draft.name.trim() !== before.name.trim()) form.name = draft.name.trim();
  if (draft.description !== before.description) form.description = draft.description;
  if (hasTypes(collection)) {
    if (draft.type && draft.type !== before.type) form.type = draft.type;
    if (draft.priority && draft.priority !== before.priority) form.priority = draft.priority;
  }
  const lists: [keyof EditForm & keyof TaskDraft, (t: string) => string[]][] = [
    ['labels', splitLabels],
    ['dependencies', splitLines],
    ['related', splitLines],
    ['files', splitLines],
  ];
  for (const [field, split] of lists) {
    const wanted = split(draft[field]);
    if (!sameList(wanted, split(before[field]))) (form as Record<string, string[]>)[field] = wanted;
  }
  return form;
}

/** Whether the form changes nothing */
export const isEmpty = (form: EditForm) => Object.keys(form).length === 0;

/** Why the draft can't be saved as it is, or null: a task has a name */
export function draftProblem(draft: TaskDraft): string | null {
  return draft.name.trim() ? null : 'A task needs a name.';
}
