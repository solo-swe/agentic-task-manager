import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  addInboxItem,
  commentOnTask,
  editTask,
  moveItem,
  resolveThread,
  settleClash,
  undoTask,
} from '../../src/lib/api/task-edits';

// A task's edit (lib/api/task-edits.ts, ATM-1171) alone: the changes' transport (review-changes' send) is faked,
// recording what it was asked and answering what the test says
const fakes = vi.hoisted(() => ({
  sent: [] as unknown[][],
  answer: { ok: true, body: {} } as unknown,
}));
vi.mock('../../src/lib/api/review-changes', () => ({
  send: async (...args: unknown[]) => (fakes.sent.push(args), fakes.answer),
}));

beforeEach(() => {
  fakes.sent = [];
  fakes.answer = { ok: true, body: {} };
});

describe('editTask', () => {
  it('is the task’s PATCH, its key a path segment, and the app’s edit_task with the same edit', async () => {
    const edit = { name: 'Better', add_labels: ['ui'] };
    await editTask('p1', 'ATM-IN-3', edit);
    await editTask('p1', 'a/b', {});
    expect(fakes.sent).toEqual([
      [
        'p1',
        {
          method: 'PATCH',
          area: 'tasks',
          resource: '/ATM-IN-3',
          body: edit,
          command: 'edit_task',
          args: { key: 'ATM-IN-3', edit },
        },
      ],
      ['p1', expect.objectContaining({ resource: '/a%2Fb', args: { key: 'a/b', edit: {} } })],
    ]);
  });

  it('answers what the transport answered, a refusal too', async () => {
    fakes.answer = { ok: false, message: 'only a person may edit a task in the inbox' };
    expect(await editTask('p1', 'ATM-1', { name: 'x' })).toEqual(fakes.answer);
  });
});

// ATM-1246: an undo and a redo, each the task's POST of its own with an empty body, and the app's command
describe('undoTask', () => {
  it('is the task’s undo or redo POST and undo_task or redo_task', async () => {
    await undoTask('p1', 'ATM-3', 'undo');
    await undoTask('p1', 'a/b', 'redo');
    expect(fakes.sent).toEqual([
      [
        'p1',
        {
          method: 'POST',
          area: 'tasks',
          resource: '/ATM-3/undo',
          body: {},
          command: 'undo_task',
          args: { key: 'ATM-3' },
        },
      ],
      [
        'p1',
        {
          method: 'POST',
          area: 'tasks',
          resource: '/a%2Fb/redo',
          body: {},
          command: 'redo_task',
          args: { key: 'a/b' },
        },
      ],
    ]);
  });
});

// ATM-1182: an inbox item added and moved through the task routes
describe('the inbox’s changes', () => {
  it('an addition is the tasks’ POST and add_task; a move the task’s status PUT and move_task_status', async () => {
    expect(await addInboxItem('p1', 'A note')).toEqual({ ok: true, body: {} });
    await moveItem('p1', 'IN 1', { status: 'discarded', reason: 'Not now.' });
    await moveItem('p1', 'ATM-IN-1', { status: 'created' });
    const added = { collection: 'inbox', text: 'A note' };
    const discarded = { status: 'discarded', reason: 'Not now.' };
    expect(fakes.sent).toEqual([
      ['p1', { method: 'POST', area: 'tasks', resource: '', body: added, command: 'add_task', args: { task: added } }],
      [
        'p1',
        {
          method: 'PUT',
          area: 'tasks',
          resource: '/IN%201/status',
          body: discarded,
          command: 'move_task_status',
          args: { key: 'IN 1', status: discarded },
        },
      ],
      [
        'p1',
        expect.objectContaining({
          resource: '/ATM-IN-1/status',
          args: { key: 'ATM-IN-1', status: { status: 'created' } },
        }),
      ],
    ]);
  });

  it('answers what the transport answered, a refusal too', async () => {
    fakes.answer = { ok: false, message: 'only a discarded item is restored' };
    expect(await moveItem('p1', 'IN-1', { status: 'created' })).toEqual(fakes.answer);
  });
});

// ATM-1233: a clash settled from the details
describe('settleClash', () => {
  it('is the settlements’ POST and the app’s settle_clash with the same settlement', async () => {
    const settlement = { clash: 'x.name.1:2+3:4', value: 'agreed' };
    await settleClash('p1', settlement);
    expect(fakes.sent).toEqual([
      [
        'p1',
        {
          method: 'POST',
          area: 'settlements',
          resource: '',
          body: settlement,
          command: 'settle_clash',
          args: { settlement },
        },
      ],
    ]);
  });

  it('answers what the transport answered, a refusal too', async () => {
    fakes.answer = { ok: false, message: 'the clash changed or was settled since' };
    expect(await settleClash('p1', { clash: 'c1' })).toEqual(fakes.answer);
  });
});

// ATM-1172: a task's conversation, written from its details
describe('the conversation’s changes', () => {
  it('a comment is the task’s comments POST and comment_on_task; a resolution the thread’s and resolve_task_thread', async () => {
    const comment = { text: 'Which one?', issue: true };
    await commentOnTask('p1', 'ATM-IN-3', comment);
    await resolveThread('p1', 'a/b', 'c 1');
    expect(fakes.sent).toEqual([
      [
        'p1',
        {
          method: 'POST',
          area: 'tasks',
          resource: '/ATM-IN-3/comments',
          body: comment,
          command: 'comment_on_task',
          args: { key: 'ATM-IN-3', comment },
        },
      ],
      [
        'p1',
        {
          method: 'POST',
          area: 'tasks',
          resource: '/a%2Fb/comments/c%201/resolution',
          body: {},
          command: 'resolve_task_thread',
          args: { key: 'a/b', thread: 'c 1' },
        },
      ],
    ]);
  });

  it('answers what the transport answered', async () => {
    fakes.answer = { ok: false, message: 'no such thread' };
    expect(await resolveThread('p1', 'ATM-1', 'c9')).toEqual(fakes.answer);
    expect(await commentOnTask('p1', 'ATM-1', { text: 'x', reply_to: 'c9' })).toEqual(fakes.answer);
  });
});
