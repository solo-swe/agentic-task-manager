import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import ItemMoves from '../../src/lib/inbox/ItemMoves.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import type { Task } from '../../src/lib/types';
import { settled } from './components.helpers';

// An inbox item's moves in its details (ATM-1172): Discard with a reason while open, Restore once discarded, through
// the inbox's routes (stubbed) by its IN-<n>
const sent = vi.hoisted(() => ({
  calls: [] as unknown[][],
  answer: { ok: true } as { ok: boolean; message?: string },
}));
vi.mock('../../src/lib/api/inbox', () => ({
  discardItem: async (...args: unknown[]) => (sent.calls.push(['discard', ...args]), sent.answer),
  restoreItem: async (...args: unknown[]) => (sent.calls.push(['restore', ...args]), sent.answer),
}));
vi.mock('../../src/lib/vocab', async (original) => ({
  ...(await original<typeof import('../../src/lib/vocab')>()),
  taskKind: (task: Task) => (task.status === 'created' ? 'todo' : task.status === 'discarded' ? 'skipped' : 'done'),
}));

const item = (status: string) => ({ id: 'u1', key: 'ATM-IN-3', name: 'A note', status }) as unknown as Task;

let reload: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  sent.calls = [];
  sent.answer = { ok: true };
  dashboard.projectId = 'p1';
  reload = vi.spyOn(dashboard.loader, 'reload').mockResolvedValue(undefined);
});
afterEach(() => {
  dashboard.projectId = null;
  reload.mockRestore();
});

describe('ItemMoves', () => {
  it('an open item is discarded with the reason asked, by its IN-<n>, then the page read again', async () => {
    const { container, baseElement } = render(ItemMoves, { task: item('created') });
    expect(container.querySelector('#detail-restore')).toBeNull();
    await fireEvent.click(container.querySelector('#detail-discard')!);
    await settled();
    const confirm = baseElement.querySelector<HTMLButtonElement>('#inbox-discard-confirm')!;
    expect(confirm).toBeDisabled();
    await fireEvent.input(baseElement.querySelector('#inbox-discard-reason')!, { target: { value: ' Not now ' } });
    await fireEvent.click(confirm);
    await waitFor(() => expect(reload).toHaveBeenCalled());
    expect(sent.calls).toEqual([['discard', 'p1', 'IN-3', 'Not now']]);
  });

  it('a discarded item is restored; an injected one has neither move', async () => {
    const { container } = render(ItemMoves, { task: item('discarded') });
    expect(container.querySelector('#detail-discard')).toBeNull();
    await fireEvent.click(container.querySelector('#detail-restore')!);
    await waitFor(() => expect(sent.calls).toEqual([['restore', 'p1', 'IN-3']]));
    const injected = render(ItemMoves, { task: item('injected') });
    expect(injected.container.querySelector('#detail-discard, #detail-restore')).toBeNull();
  });

  it('an item of a project without keys is named by its number, not its UUID', async () => {
    const task = { id: '00000000-0000-4000-8000-000000000007', number: 7, name: 'N', status: 'discarded' };
    const { container } = render(ItemMoves, { task: task as unknown as Task });
    await fireEvent.click(container.querySelector('#detail-restore')!);
    await waitFor(() => expect(sent.calls).toEqual([['restore', 'p1', 'IN-7']]));
  });

  it('a refusal is said, and the page not read again', async () => {
    sent.answer = { ok: false, message: 'only a person may restore in the inbox' };
    const { container } = render(ItemMoves, { task: item('discarded') });
    await fireEvent.click(container.querySelector('#detail-restore')!);
    await waitFor(() =>
      expect(container.querySelector('.item-move-problem')).toHaveTextContent('only a person may restore'),
    );
    expect(reload).not.toHaveBeenCalled();
  });
});
