import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TaskConversation from '../../src/lib/details/TaskConversation.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { Task } from '../../src/lib/types';

// A task's conversation in its details (ATM-1172): its threads, a reply box on each, a box starting one, Resolve on an
// open issue; written through the task's routes (stubbed), then the page read again
const sent = vi.hoisted(() => ({
  comments: [] as unknown[][],
  resolved: [] as unknown[][],
  answer: { ok: true, body: {} } as { ok: boolean; message?: string; body?: unknown },
}));
vi.mock('../../src/lib/api/task-edits', () => ({
  commentOnTask: async (...args: unknown[]) => (sent.comments.push(args), sent.answer),
  resolveThread: async (...args: unknown[]) => (sent.resolved.push(args), sent.answer),
}));

const task = (comments: unknown[]) =>
  ({ id: 'u1', key: 'ATM-IN-3', name: 'A note', status: 'created', comments }) as unknown as Task;
const thread = [
  { id: 'c1', text: 'Which one?', by: 'claude:1', at: '2026-12-01T10:00:00Z', issue: true },
  { id: 'c2', text: 'This one', by: 'hakan', at: '2026-12-01T11:00:00Z', reply_to: 'c1' },
];

let reload: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  sent.comments = [];
  sent.resolved = [];
  sent.answer = { ok: true, body: {} };
  dashboard.projectId = 'p1';
  reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined);
});
afterEach(() => {
  dashboard.projectId = null;
  reload.mockRestore();
});

describe('TaskConversation', () => {
  it('each thread with its comments, who wrote them, and an open issue marked', () => {
    const { container } = render(TaskConversation, { task: task(thread), writable: true });
    const threads = [...container.querySelectorAll<HTMLElement>('.conversation-thread')];
    expect(threads.map((t) => [t.dataset.thread, t.dataset.issue])).toEqual([['c1', 'true']]);
    expect([...threads[0].querySelectorAll('.conversation-by')].map((b) => b.textContent)).toEqual([
      'claude:1',
      'hakan',
    ]);
    expect(threads[0].querySelector('.conversation-issue')).toHaveTextContent('Issue');
    expect(threads[0].querySelector('[data-action="resolve"]')).not.toBeNull();
  });

  it('a resolved thread says who resolved it, and has no Resolve; none at all: says so', () => {
    const resolved = [...thread, { id: 'c3', by: 'hakan', reply_to: 'c1', resolved: true }];
    const { container } = render(TaskConversation, { task: task(resolved), writable: true });
    expect(container.querySelector('.conversation-event')).toHaveTextContent('Resolved by hakan');
    expect(container.querySelector('[data-action="resolve"]')).toBeNull();
    const empty = render(TaskConversation, { task: task([]), writable: true });
    expect(empty.container.querySelector('.conversation-empty')).toHaveTextContent('No conversation yet.');
  });

  it('a thread started, as an issue when ticked, a reply and a resolution: each sent, then the page read again', async () => {
    const { container } = render(TaskConversation, { task: task(thread), writable: true });
    const start = container.querySelector<HTMLButtonElement>('#conversation-start')!;
    expect(start).toBeDisabled();
    await fireEvent.input(container.querySelector('#conversation-new')!, { target: { value: ' Why? ' } });
    await fireEvent.click(container.querySelector('#conversation-issue')!);
    await fireEvent.click(start);
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    expect(sent.comments).toEqual([['p1', 'ATM-IN-3', { text: 'Why?', issue: true }]]);
    // The box emptied, the Issue box unticked
    expect(container.querySelector('#conversation-new')).toHaveValue('');
    expect(container.querySelector('#conversation-issue')).not.toBeChecked();

    await fireEvent.input(container.querySelector('[aria-label="Reply to c1"]')!, { target: { value: 'Done' } });
    await fireEvent.click(container.querySelector('[data-action="reply"]')!);
    await waitFor(() => expect(sent.comments).toHaveLength(2));
    expect(sent.comments[1]).toEqual(['p1', 'ATM-IN-3', { text: 'Done', reply_to: 'c1' }]);

    await fireEvent.click(container.querySelector('[data-action="resolve"]')!);
    await waitFor(() => expect(sent.resolved).toEqual([['p1', 'ATM-IN-3', 'c1']]));
  });

  it('a refusal is said, and the draft kept', async () => {
    sent.answer = { ok: false, message: 'only a person may comment in the inbox' };
    const { container } = render(TaskConversation, { task: task([]), writable: true });
    await fireEvent.input(container.querySelector('#conversation-new')!, { target: { value: 'Hi' } });
    await fireEvent.click(container.querySelector('#conversation-start')!);
    await waitFor(() =>
      expect(container.querySelector('.conversation-problem')).toHaveTextContent('only a person may comment'),
    );
    expect(container.querySelector('#conversation-new')).toHaveValue('Hi');
    expect(reload).not.toHaveBeenCalled();
  });

  it('read only (an archived task): no boxes, no Resolve', () => {
    const { container } = render(TaskConversation, { task: task(thread), writable: false });
    expect(container.querySelector('textarea')).toBeNull();
    expect(container.querySelector('button')).toBeNull();
  });
});
