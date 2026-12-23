import { describe, expect, it, vi } from 'vitest';
import type { Task } from '../../src/lib/types';

// A task's conversation (lib/conversation.ts, ATM-1172) alone: the status's kind is vocab's, stubbed by status
vi.mock('../../src/lib/vocab', () => ({
  taskKind: (task: Task) => (task.status === 'created' || task.status === 'todo' ? 'todo' : 'done'),
}));
const { CONVERSATION_MARKS, conversationMark, threadsOf, writerOf } = await import('../../src/lib/conversation');

const task = (comments: unknown[], more: Partial<Task> = {}) =>
  ({ id: 't', name: 'T', status: 'created', comments, ...more }) as unknown as Task;

describe('threadsOf', () => {
  it('no comments, no threads', () => {
    expect(threadsOf(task([]))).toEqual([]);
    expect(threadsOf({ id: 't', name: 'T', status: 'created' } as unknown as Task)).toEqual([]);
  });

  it('each first comment a thread, oldest first, its replies after it; a reply to no thread left out', () => {
    const c1 = { id: 'c1', text: 'one' };
    const c2 = { id: 'c2', text: 'two' };
    const r1 = { id: 'c3', text: 're one', reply_to: 'c1' };
    const lost = { id: 'c4', text: 'lost', reply_to: 'c9' };
    const r2 = { id: 'c5', text: 're two', reply_to: 'c2' };
    expect(threadsOf(task([c1, c2, r1, lost, r2]))).toEqual([
      { id: 'c1', comments: [c1, r1], issue: false },
      { id: 'c2', comments: [c2, r2], issue: false },
    ]);
  });

  it.each([
    ['ticked', [{ id: 'c1', issue: true }], true],
    [
      'ticked, then unticked by a reply',
      [
        { id: 'c1', issue: true },
        { id: 'c2', reply_to: 'c1', issue: false },
      ],
      false,
    ],
    ['ticked by a reply', [{ id: 'c1' }, { id: 'c2', reply_to: 'c1', issue: true }], true],
    [
      'resolved',
      [
        { id: 'c1', issue: true },
        { id: 'c2', reply_to: 'c1', resolved: true },
      ],
      false,
    ],
    [
      'reopened after its resolution',
      [
        { id: 'c1', issue: true },
        { id: 'c2', reply_to: 'c1', resolved: true },
        { id: 'c3', reply_to: 'c1', issue: true },
      ],
      true,
    ],
    [
      'a reply saying nothing of it',
      [
        { id: 'c1', issue: true },
        { id: 'c2', reply_to: 'c1' },
      ],
      true,
    ],
  ])('a thread %s: an open issue is %s', (_, comments, issue) => {
    expect(threadsOf(task(comments))[0].issue).toBe(issue);
  });
});

describe('conversationMark', () => {
  const open = [{ id: 'c1', issue: true }];
  it('an open task with an open issue: a question for you, or waiting on another project’s requester', () => {
    expect(conversationMark(task(open))).toBe('for-you');
    expect(conversationMark(task(open, { from_project: 'other' }))).toBe('requester');
    expect(CONVERSATION_MARKS['for-you']).toBe('Question for you');
  });

  it('none without an open issue, or once the task isn’t open', () => {
    expect(conversationMark(task([{ id: 'c1' }]))).toBeNull();
    expect(conversationMark(task(open, { status: 'injected' }))).toBeNull();
  });
});

describe('writerOf', () => {
  it('its writer, with their project when another; someone when it names none', () => {
    expect(writerOf({ id: 'c1', by: 'hakan' } as never)).toBe('hakan');
    expect(writerOf({ id: 'c1', by: 'claude:1', from_project: 'compmd' } as never)).toBe('claude:1 (compmd)');
    expect(writerOf({ id: 'c1' } as never)).toBe('someone');
  });
});
