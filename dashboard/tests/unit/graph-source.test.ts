import { describe, expect, it, vi } from 'vitest';
import type { TaskGraph } from '$generated/api';
import { GraphSource } from '../../src/lib/graph/graph-source.svelte';

// Where the graph reads its nodes (lib/graph/graph-source.svelte.ts, ATM-1224): atm's graph of the project asked last,
// kept while it is asked again, never another project's; atm's read is the loader given
const graphOf = (id: string): TaskGraph => ({ working: [], archived: [{ id, name: id } as never] });

/** A loader whose answers the test gives, in any order */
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

  it('asked ahead, asks for a project’s graph only when it holds none of it (ATM-1238)', async () => {
    const load = vi.fn(async (project: string) => graphOf(project));
    const source = new GraphSource(load);
    await source.ahead('p1');
    expect(source.current).toEqual(graphOf('p1'));
    await source.ahead('p1');
    expect(load).toHaveBeenCalledTimes(1);
    // Another project's: its own asked, the last one's not shown for it
    await source.ahead('p2');
    expect(load).toHaveBeenCalledTimes(2);
    expect(source.current).toEqual(graphOf('p2'));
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
