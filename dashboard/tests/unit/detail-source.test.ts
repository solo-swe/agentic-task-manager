import { describe, expect, it, vi } from 'vitest';
import { DetailSource } from '../../src/lib/detail-source.svelte';
import type { DetailContent } from '../../src/lib/task-detail';
import type { Task } from '../../src/lib/types';

const answer = (id: string): DetailContent => ({ task: { id, name: id } as Task, linked: new Map() });

function deferred() {
  const pending: { key: string; give: (shown: DetailContent | null) => void; fail: (e: Error) => void }[] = [];
  const load = vi.fn(
    (_project: string, key: string) =>
      new Promise<DetailContent | null>((give, fail) => pending.push({ key, give, fail })),
  );
  return { load, pending };
}

describe('DetailSource', () => {
  it('shows atm’s answer for the task asked; none for a key of no task', async () => {
    const shown = new DetailSource(async (_p, key) => (key === 'T-1' ? answer('T-1') : null));
    await shown.show('p1', 'T-1', 'tasks');
    expect(shown.current?.task.id).toBe('T-1');
    expect(shown.missing).toBe(false);
    await shown.show('p1', 'T-9', 'tasks');
    expect(shown.current).toBeNull();
    expect(shown.missing).toBe(true);
  });

  it('asks nothing without a project or a key, and shows nothing', async () => {
    const load = vi.fn(async () => answer('T-1'));
    const shown = new DetailSource(load);
    await shown.show(null, 'T-1', 'tasks');
    await shown.show('p1', null, 'tasks');
    expect(load).not.toHaveBeenCalled();
    expect([shown.current, shown.missing]).toEqual([null, false]);
  });

  it('asks the collection named', async () => {
    const load = vi.fn(async () => answer('IN-1'));
    await new DetailSource(load).show('p1', 'IN-1', 'inbox');
    expect(load).toHaveBeenCalledWith('p1', 'IN-1', 'inbox');
  });

  it('keeps the task while it is asked again; another task is never shown with the last one’s answer', async () => {
    const { load, pending } = deferred();
    const shown = new DetailSource(load);
    const first = shown.show('p1', 'T-1', 'tasks');
    pending[0].give(answer('T-1'));
    await first;
    void shown.show('p1', 'T-1', 'tasks');
    expect(shown.current?.task.id).toBe('T-1');
    void shown.show('p1', 'T-2', 'tasks');
    expect(shown.current).toBeNull();
  });

  it('an answer for a task asked before the last is dropped', async () => {
    const { load, pending } = deferred();
    const shown = new DetailSource(load);
    const one = shown.show('p1', 'T-1', 'tasks');
    const two = shown.show('p1', 'T-2', 'tasks');
    pending[1].give(answer('T-2'));
    await two;
    pending[0].give(answer('T-1'));
    await one;
    expect(shown.current?.task.id).toBe('T-2');
  });

  it('a failed read is logged, the last answer kept; a stale failure isn’t logged', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { load, pending } = deferred();
    const shown = new DetailSource(load);
    const first = shown.show('p1', 'T-1', 'tasks');
    pending[0].give(answer('T-1'));
    await first;
    const again = shown.show('p1', 'T-1', 'tasks');
    pending[1].fail(new Error('HTTP 500'));
    await again;
    expect(shown.current?.task.id).toBe('T-1');
    expect(error).toHaveBeenCalledWith('Loading the task failed:', expect.any(Error));
    error.mockClear();
    const stale = shown.show('p1', 'T-1', 'tasks');
    void shown.show('p1', 'T-2', 'tasks');
    pending[2].fail(new Error('HTTP 500'));
    await stale;
    expect(error).not.toHaveBeenCalled();
    error.mockRestore();
  });

  it('a failed read should say so until atm answers for the task, or another task is asked', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { load, pending } = deferred();
    const shown = new DetailSource(load);
    const first = shown.show('p1', 'T-1', 'tasks');
    pending[0].fail(new Error('HTTP 500'));
    await first;
    expect([shown.current, shown.missing, shown.failed]).toEqual([null, false, true]);
    const again = shown.show('p1', 'T-1', 'tasks');
    expect(shown.failed).toBe(true);
    pending[1].give(answer('T-1'));
    await again;
    expect(shown.failed).toBe(false);
    const failing = shown.show('p1', 'T-1', 'tasks');
    pending[2].fail(new Error('HTTP 500'));
    await failing;
    expect(shown.failed).toBe(true);
    void shown.show('p1', 'T-2', 'tasks');
    expect(shown.failed).toBe(false);
    error.mockRestore();
  });
});
