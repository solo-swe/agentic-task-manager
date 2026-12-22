import { describe, expect, it } from 'vitest';
import {
  collectionOf,
  draftOf,
  draftProblem,
  editable,
  formOf,
  hasTypes,
  isEmpty,
  splitLabels,
  splitLines,
  type TaskDraft,
} from '../../src/lib/task-edit';
import type { Task } from '../../src/lib/types';

const task = (fields: Partial<Task> & { derived?: { kind?: string } } = {}): Task =>
  ({
    id: 'u1',
    key: 'ATM-1',
    name: 'One',
    status: 'todo',
    description: '',
    type: 'feature',
    phase: 0,
    ...fields,
  }) as Task;

// The page shows a task by its key: here, a UUID's key is its last part upper-cased
const refLabel = (id: string) => (id.startsWith('u') ? `ATM-${id.slice(1)}` : id);

const full = task({
  description: 'Text',
  priority: 'P2',
  labels: ['ui', 'api'],
  dependencies: ['u2', 'LFB-7'],
  related: ['u3'],
  files: ['a.rs', 'docs/'],
});

describe('draftOf', () => {
  it('shows each field as the form holds it: labels on a line, the lists a line each, tasks by key', () => {
    expect(draftOf(full, refLabel)).toEqual({
      name: 'One',
      description: 'Text',
      type: 'feature',
      priority: 'P2',
      labels: 'ui, api',
      dependencies: 'ATM-2\nLFB-7',
      related: 'ATM-3',
      files: 'a.rs\ndocs/',
    });
  });

  it('shows a field the task hasn’t as empty', () => {
    const bare = { id: 'u1', status: 'todo' } as Task;
    expect(draftOf(bare, refLabel)).toEqual({
      name: '',
      description: '',
      type: '',
      priority: '',
      labels: '',
      dependencies: '',
      related: '',
      files: '',
    });
  });
});

describe('formOf', () => {
  const before = draftOf(full, refLabel);
  const edited = (change: Partial<TaskDraft>) => ({ ...before, ...change });

  it('sends nothing when nothing changed, or only blank space and order-preserving repeats did', () => {
    expect(formOf(before, before, 'tasks')).toEqual({});
    expect(
      formOf(before, edited({ name: ' One ', labels: 'ui,  api, ui', files: 'a.rs\n\ndocs/\n' }), 'tasks'),
    ).toEqual({});
    expect(isEmpty(formOf(before, before, 'tasks'))).toBe(true);
  });

  it('sends each changed field, the lists whole', () => {
    const form = formOf(
      before,
      edited({
        name: 'One, better ',
        description: 'More text',
        type: 'bugfix',
        priority: 'P1',
        labels: 'api, cli',
        dependencies: 'ATM-2',
        related: '',
        files: 'a.rs\nb.rs',
      }),
      'tasks',
    );
    expect(form).toEqual({
      name: 'One, better',
      description: 'More text',
      type: 'bugfix',
      priority: 'P1',
      labels: ['api', 'cli'],
      dependencies: ['ATM-2'],
      related: [],
      files: ['a.rs', 'b.rs'],
    });
  });

  it('counts a list in another order as changed', () => {
    expect(formOf(before, edited({ labels: 'api, ui' }), 'tasks')).toEqual({ labels: ['api', 'ui'] });
  });

  it('never sends a type or a priority for the inbox, nor an emptied one', () => {
    expect(formOf(before, edited({ type: 'bugfix', priority: 'P1' }), 'inbox')).toEqual({});
    expect(formOf(before, edited({ type: '', priority: '' }), 'tasks')).toEqual({});
  });
});

describe('editable', () => {
  it('edits a working task of the tasks whatever its status, never an archived one', () => {
    for (const kind of ['todo', 'active', 'done', 'skipped'])
      expect(editable(task({ derived: { kind } } as Partial<Task>), false, 'tasks')).toBe(true);
    expect(editable(task(), true, 'tasks')).toBe(false);
  });

  it('edits an inbox item only while it is open', () => {
    expect(editable(task({ derived: { kind: 'todo' } } as Partial<Task>), false, 'inbox')).toBe(true);
    expect(editable(task(), false, 'inbox')).toBe(true);
    for (const kind of ['done', 'skipped'])
      expect(editable(task({ derived: { kind } } as Partial<Task>), false, 'inbox')).toBe(false);
    expect(editable(task(), true, 'inbox')).toBe(false);
  });
});

describe('the collection', () => {
  it('is the tasks unless the file says inbox', () => {
    expect(collectionOf(undefined)).toBe('tasks');
    expect(collectionOf({})).toBe('tasks');
    expect(collectionOf({ collection: 'tasks' })).toBe('tasks');
    expect(collectionOf({ collection: 'inbox' })).toBe('inbox');
    expect(collectionOf({ collection: 3 })).toBe('tasks');
    expect([hasTypes('tasks'), hasTypes('inbox')]).toEqual([true, false]);
  });
});

describe('splitting', () => {
  it('trims, drops empty entries and repeats', () => {
    expect(splitLabels(' a, b ,,a, ')).toEqual(['a', 'b']);
    expect(splitLabels('')).toEqual([]);
    expect(splitLines('x\n  y \n\nx\n')).toEqual(['x', 'y']);
  });
});

describe('draftProblem', () => {
  it('asks for a name, and nothing else', () => {
    expect(draftProblem(draftOf(full, refLabel))).toBeNull();
    expect(draftProblem({ ...draftOf(full, refLabel), name: '  ' })).toBe('A task needs a name.');
  });
});
