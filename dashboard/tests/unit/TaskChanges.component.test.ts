import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import TaskChanges from '../../src/lib/details/TaskChanges.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { Task } from '../../src/lib/types';

// A task's history and undo in its details (ATM-1246): atm's revisions and what an undo and a redo would do (the read
// stubbed), Undo and Redo sent through the task's routes (stubbed), then the page read again
const fakes = vi.hoisted(() => ({
  answer: null as unknown,
  sent: [] as unknown[][],
  result: { ok: true, body: {} } as { ok: boolean; message?: string; body?: unknown },
}));
vi.mock('../../src/lib/details/task-changes', async (actual) => ({
  ...(await actual<typeof import('../../src/lib/details/task-changes')>()),
  loadTaskChanges: async () => fakes.answer,
}));
vi.mock('../../src/lib/api/task-edits', () => ({
  undoTask: async (...args: unknown[]) => (fakes.sent.push(args), fakes.result),
}));

const task = { id: 'u1', key: 'ATM-3', name: 'One', status: 'todo' } as unknown as Task;
const history = {
  revisions: [
    { name: '2', author: 'claude:0f56a916', at: '2026-12-01T10:00:00Z', changed: ['status', 'started_at'] },
    { name: '1', author: 'Ada', at: '2026-12-01T09:00:00Z', changed: null },
  ],
  more: true,
  trimmed: false,
};

let reload: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  fakes.sent = [];
  fakes.result = { ok: true, body: {} };
  dashboard.projectId = 'p1';
  reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined);
});
afterEach(() => {
  dashboard.projectId = null;
  reload.mockRestore();
});

describe('TaskChanges', () => {
  it('lists the revisions by who wrote them and the fields they changed, and says when older ones are left out', async () => {
    fakes.answer = { history, undo: null, redo: null };
    const { container } = render(TaskChanges, { task });
    await waitFor(() => expect(container.querySelector('#detail-revisions')).not.toBeNull());
    const rows = [...container.querySelectorAll('.changes-revision')];
    expect(rows.map((r) => r.querySelector('.changes-by')?.textContent)).toEqual(['claude:0f56a916', 'Ada']);
    expect(rows.map((r) => r.querySelector('.changes-fields')?.textContent)).toEqual([
      'status, started_at',
      'fields unknown',
    ]);
    expect(container.querySelector('.changes-more')).toHaveTextContent('Older changes not shown');
    expect(container.querySelector('#detail-undo')).toBeNull();
  });

  it('shows nothing where the store keeps no history and there is nothing to undo', async () => {
    fakes.answer = { history: null, undo: null, redo: null };
    const { container } = render(TaskChanges, { task });
    await Promise.resolve();
    expect(container.querySelector('#detail-changes')).toBeNull();
  });

  it('Undo names the change and sends it, then the page is read again; a refusal is said', async () => {
    fakes.answer = { history: null, undo: { kind: 'edit' }, redo: { kind: 'status', command: 'start' } };
    const { container } = render(TaskChanges, { task });
    await waitFor(() => expect(container.querySelector('#detail-undo')).not.toBeNull());
    expect(container.querySelector('#detail-undo')).toHaveTextContent('Undo edit');
    expect(container.querySelector('#detail-redo')).toHaveTextContent('Redo start');
    await fireEvent.click(container.querySelector('#detail-undo')!);
    await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    expect(fakes.sent).toEqual([['p1', 'ATM-3', 'undo']]);
    fakes.result = { ok: false, message: "ATM-3's name was changed since: its edit can't be undone" };
    await fireEvent.click(container.querySelector('#detail-redo')!);
    await waitFor(() => expect(container.querySelector('.changes-problem')).not.toBeNull());
    expect(container.querySelector('.changes-problem')).toHaveTextContent('name was changed since');
    expect(reload).toHaveBeenCalledTimes(1);
  });
});
