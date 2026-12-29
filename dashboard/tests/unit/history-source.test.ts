import { describe, expect, it, vi } from 'vitest';
import type { TaskHistory } from '$generated/api';
import { HistorySource } from '../../src/lib/progress/history-source.svelte';

const historyOf = (id: string): TaskHistory => ({ working: [], archived: [{ id, name: id } as never] });

function deferred() {
  const pending: { give: (h: TaskHistory) => void; fail: (e: Error) => void }[] = [];
  const load = vi.fn(() => new Promise<TaskHistory>((give, fail) => pending.push({ give, fail })));
  return { load, pending };
}

describe('HistorySource', () => {
  it('shows atm’s history of the project asked; asks nothing for none', async () => {
    const load = vi.fn(async (project: string) => historyOf(project));
    const source = new HistorySource(load);
    await source.show(null);
    expect(load).not.toHaveBeenCalled();
    await source.show('p1');
    expect(source.current).toEqual(historyOf('p1'));
  });

  it('keeps the history while asked again; another project’s shows nothing until it answers', async () => {
    const { load, pending } = deferred();
    const source = new HistorySource(load);
    const first = source.show('p1');
    pending[0].give(historyOf('p1'));
    await first;
    void source.show('p1');
    expect(source.current).toEqual(historyOf('p1'));
    void source.show('p2');
    expect(source.current).toBeNull();
  });

  it('wanted, asks once for each version of a project’s data, and again after a failure (ATM-1238)', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const load = vi.fn(async (project: string) => historyOf(project));
    const source = new HistorySource(load);
    await source.want('p1', 1);
    await source.want('p1', 1);
    expect(load).toHaveBeenCalledTimes(1);
    expect(source.current).toEqual(historyOf('p1'));
    await source.want('p1', 2);
    await source.want('p2', 2);
    expect(load).toHaveBeenCalledTimes(3);
    expect(source.current).toEqual(historyOf('p2'));
    load.mockRejectedValueOnce(new Error('HTTP 500'));
    await source.want('p2', 3);
    await source.want('p2', 3);
    expect(load).toHaveBeenCalledTimes(5);
    error.mockRestore();
  });

  it('seeded with the Progress tab’s page, asks nothing for that version and drops an ask still out (ATM-1352)', async () => {
    const { load, pending } = deferred();
    const source = new HistorySource(load);
    const out = source.show('p1');
    source.seed('p1', 4, historyOf('seeded'));
    pending[0].give(historyOf('late'));
    await out;
    expect(source.current).toEqual(historyOf('seeded'));
    await source.want('p1', 4);
    expect(load).toHaveBeenCalledOnce();
    void source.want('p1', 5);
    expect(load).toHaveBeenCalledTimes(2);
  });

  it('an answer to an earlier ask is dropped; a failure is logged and keeps the last history', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { load, pending } = deferred();
    const source = new HistorySource(load);
    const one = source.show('p1');
    const two = source.show('p1');
    pending[1].give(historyOf('new'));
    await two;
    pending[0].give(historyOf('old'));
    await one;
    expect(source.current).toEqual(historyOf('new'));
    const failing = source.show('p1');
    pending[2].fail(new Error('HTTP 500'));
    await failing;
    expect(source.current).toEqual(historyOf('new'));
    expect(error).toHaveBeenCalledWith('Loading the history failed:', expect.any(Error));
    error.mockRestore();
  });
});
