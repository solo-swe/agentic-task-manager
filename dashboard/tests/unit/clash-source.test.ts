import { describe, expect, it, vi } from 'vitest';
import type { FieldClash, ProjectClashes } from '$generated/api';
import { ClashSource } from '../../src/lib/clash-source.svelte';

// Where the cards and the details read the clashes (lib/clash-source.svelte.ts, ATM-1233): atm's clashes of the
// project asked last, kept while asked again, never another project's; atm's read is the loader given
const clash = (id: string): FieldClash => ({ id, task: 'T-1', field: 'name', kept: null, sides: [] });
const of = (...ids: string[]): ProjectClashes => ({ clashes: ids.map(clash) });

function deferred() {
  const pending: { give: (c: ProjectClashes) => void; fail: (e: Error) => void }[] = [];
  const load = vi.fn(() => new Promise<ProjectClashes>((give, fail) => pending.push({ give, fail })));
  return { load, pending };
}

describe('ClashSource', () => {
  it('shows the project’s clashes; none and nothing asked for no project', async () => {
    const load = vi.fn(async () => of('c1'));
    const source = new ClashSource(load);
    await source.show(null);
    expect(load).not.toHaveBeenCalled();
    expect(source.current).toEqual([]);
    await source.show('p1');
    expect(source.current).toEqual([clash('c1')]);
  });

  it('keeps them while asked again; another project’s shows none until it answers', async () => {
    const { load, pending } = deferred();
    const source = new ClashSource(load);
    const first = source.show('p1');
    pending[0].give(of('c1'));
    await first;
    void source.show('p1');
    expect(source.current).toEqual([clash('c1')]);
    void source.show('p2');
    expect(source.current).toEqual([]);
  });

  it('an earlier answer is dropped, a settlement’s answer replaces them and drops an ask still out; a failure keeps them', async () => {
    const error = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { load, pending } = deferred();
    const source = new ClashSource(load);
    const one = source.show('p1');
    const two = source.show('p1');
    pending[1].give(of('new'));
    await two;
    pending[0].give(of('old'));
    await one;
    expect(source.current).toEqual([clash('new')]);
    const out = source.show('p1');
    source.replace([clash('settled')]);
    pending[2].give(of('stale'));
    await out;
    expect(source.current).toEqual([clash('settled')]);
    const failing = source.show('p1');
    pending[3].fail(new Error('HTTP 500'));
    await failing;
    expect(source.current).toEqual([clash('settled')]);
    expect(error).toHaveBeenCalledWith('Loading the clashes failed:', expect.any(Error));
    error.mockRestore();
  });
});
