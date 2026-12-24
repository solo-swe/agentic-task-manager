import { describe, expect, it, vi } from 'vitest';
import type { AgentWork } from '$generated/api';
import { WorkSource } from '../../src/lib/agents/work-source.svelte';

// Where the Agents tab reads its work (lib/agents/work-source.svelte.ts, ATM-1231): atm's work of the project asked
// last, kept while it is asked again, never another project's; atm's read is the loader given
const workOf = (id: string): AgentWork => ({ working: [], archived: [{ id, name: id } as never] });

/** A loader whose answers the test gives, in any order */
function deferred() {
  const pending: { give: (w: AgentWork) => void; fail: (e: Error) => void }[] = [];
  const load = vi.fn(() => new Promise<AgentWork>((give, fail) => pending.push({ give, fail })));
  return { load, pending };
}

describe('WorkSource', () => {
  it('shows atm’s work of the project asked; asks nothing for none', async () => {
    const load = vi.fn(async (project: string) => workOf(project));
    const source = new WorkSource(load);
    await source.show(null);
    expect(load).not.toHaveBeenCalled();
    await source.show('p1');
    expect(source.current).toEqual(workOf('p1'));
  });

  it('keeps the work while it is asked again; another project’s shows nothing until it answers', async () => {
    const { load, pending } = deferred();
    const source = new WorkSource(load);
    const first = source.show('p1');
    pending[0].give(workOf('p1'));
    await first;
    void source.show('p1');
    expect(source.current).toEqual(workOf('p1'));
    void source.show('p2');
    expect(source.current).toBeNull();
  });

  it('an answer to an earlier ask is dropped; a failure is logged and keeps the last work', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { load, pending } = deferred();
    const source = new WorkSource(load);
    const one = source.show('p1');
    const two = source.show('p1');
    pending[1].give(workOf('new'));
    await two;
    pending[0].give(workOf('old'));
    await one;
    expect(source.current).toEqual(workOf('new'));
    const failing = source.show('p1');
    pending[2].fail(new Error('HTTP 500'));
    await failing;
    expect(source.current).toEqual(workOf('new'));
    expect(error).toHaveBeenCalledWith('Loading the agent work failed:', expect.any(Error));
    error.mockRestore();
  });
});
