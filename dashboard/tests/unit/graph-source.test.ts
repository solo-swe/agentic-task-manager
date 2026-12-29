import { describe, expect, it, vi } from 'vitest';
import type { TaskGraph } from '$generated/api';
import { GraphSource } from '../../src/lib/graph/graph-source.svelte';

const graphOf = (id: string): TaskGraph => ({ working: [], archived: [{ id, name: id } as never] });

function deferred() {
  const pending: { give: (g: TaskGraph) => void; fail: (e: Error) => void }[] = [];
  const load = vi.fn(() => new Promise<TaskGraph>((give, fail) => pending.push({ give, fail })));
  return { load, pending };
}

describe('GraphSource', () => {
  it('shows atm’s graph of the project asked; asks nothing for none', async () => {
    const load = vi.fn(async (project: string) => graphOf(project));
    const source = new GraphSource(load);
    await source.show(null);
    expect(load).not.toHaveBeenCalled();
    await source.show('p1');
    expect(source.current).toEqual(graphOf('p1'));
  });

  it('keeps the graph while it is asked again; another project’s graph shows nothing until it answers', async () => {
    const { load, pending } = deferred();
    const source = new GraphSource(load);
    const first = source.show('p1');
    pending[0].give(graphOf('p1'));
    await first;
    void source.show('p1');
    expect(source.current).toEqual(graphOf('p1'));
    void source.show('p2');
    expect(source.current).toBeNull();
  });

  it('wanted as of a load, asks only for a project or a load it holds no graph of', async () => {
    const load = vi.fn(async (project: string) => graphOf(project));
    const source = new GraphSource(load);
    await source.want('p1', 1);
    expect(source.current).toEqual(graphOf('p1'));
    await source.want('p1', 1);
    expect(load).toHaveBeenCalledTimes(1);
    await source.want('p1', 2);
    expect(load).toHaveBeenCalledTimes(2);
    await source.want('p2', 2);
    expect(load).toHaveBeenCalledTimes(3);
    expect(source.current).toEqual(graphOf('p2'));
  });

  it('seeded with the Graph tab’s page, asks nothing for that load; a later load asks again (ATM-1352)', async () => {
    const load = vi.fn(async (project: string) => graphOf(project));
    const source = new GraphSource(load);
    source.seed('p1', 5, graphOf('seeded'));
    await source.want('p1', 5);
    expect(load).not.toHaveBeenCalled();
    expect(source.current).toEqual(graphOf('seeded'));
    await source.want('p1', 6);
    expect(source.current).toEqual(graphOf('p1'));
  });

  it('a seed drops the answer to an ask still out', async () => {
    const { load, pending } = deferred();
    const source = new GraphSource(load);
    const out = source.show('p1');
    source.seed('p1', 1, graphOf('seeded'));
    pending[0].give(graphOf('late'));
    await out;
    expect(source.current).toEqual(graphOf('seeded'));
  });

  it('a failed want is asked again for the same load', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const load = vi.fn<(project: string) => Promise<TaskGraph>>().mockRejectedValueOnce(new Error('HTTP 500'));
    load.mockResolvedValue(graphOf('p1'));
    const source = new GraphSource(load);
    await source.want('p1', 1);
    await source.want('p1', 1);
    expect(load).toHaveBeenCalledTimes(2);
    expect(source.current).toEqual(graphOf('p1'));
    error.mockRestore();
  });

  it('an answer to an earlier ask is dropped; a failure is logged and keeps the last graph', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { load, pending } = deferred();
    const source = new GraphSource(load);
    const one = source.show('p1');
    const two = source.show('p1');
    pending[1].give(graphOf('new'));
    await two;
    pending[0].give(graphOf('old'));
    await one;
    expect(source.current).toEqual(graphOf('new'));
    const failing = source.show('p1');
    pending[2].fail(new Error('HTTP 500'));
    await failing;
    expect(source.current).toEqual(graphOf('new'));
    expect(error).toHaveBeenCalledWith('Loading the graph failed:', expect.any(Error));
    error.mockRestore();
  });
});
