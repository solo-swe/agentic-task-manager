import { beforeEach, describe, expect, it, vi } from 'vitest';
import { commentOnTask, editTask, resolveThread } from '../../src/lib/api/task-edits';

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
