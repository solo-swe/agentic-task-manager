import { describe, expect, it } from 'vitest';
import { KEPT_PROJECTS, ProjectCache, type KeptProject } from '../../src/lib/project-cache.svelte';

// The last few projects shown (lib/project-cache.svelte.ts), kept to show again at once (T-525)

/** A project as loaded, told apart by its validators' ETag */
const project = (etag: string): KeptProject =>
  ({ loaded: {}, validators: { etag }, claims: new Map(), worktrees: [], worktreesValidators: undefined }) as never;

describe('ProjectCache', () => {
  it('empty: nothing kept, no names', () => {
    const cache = new ProjectCache();
    expect([cache.get('default/p1'), cache.has('default/p1'), cache.names]).toEqual([undefined, false, {}]);
  });

  it('keeps a project under its key, with its name; kept again, the latest replaces it', () => {
    const cache = new ProjectCache();
    cache.keep('default/p1', 'One', project('a'));
    expect([cache.has('default/p1'), cache.get('default/p1')?.validators, cache.names]).toEqual([
      true,
      { etag: 'a' },
      { 'default/p1': 'One' },
    ]);
    cache.keep('default/p1', 'One renamed', project('b'));
    expect([cache.get('default/p1')?.validators, cache.names]).toEqual([
      { etag: 'b' },
      { 'default/p1': 'One renamed' },
    ]);
  });

  it('the same id in two workspaces is two projects', () => {
    const cache = new ProjectCache();
    cache.keep('default/p1', 'Home', project('a'));
    cache.keep('work/p1', 'Work', project('b'));
    expect([cache.get('default/p1')?.validators, cache.get('work/p1')?.validators]).toEqual([
      { etag: 'a' },
      { etag: 'b' },
    ]);
  });

  it('a name unchanged leaves the names as they were (nothing drawn again)', () => {
    const cache = new ProjectCache();
    cache.keep('default/p1', 'One', project('a'));
    const names = cache.names;
    cache.keep('default/p1', 'One', project('b'));
    expect(cache.names).toBe(names);
  });

  it(`keeps ${KEPT_PROJECTS} by default; past its size the least recently kept goes, its name stays`, () => {
    const cache = new ProjectCache();
    for (let i = 1; i <= KEPT_PROJECTS; i++) cache.keep(`default/p${i}`, `P${i}`, project(`${i}`));
    // p1 kept again: the latest, so p2 is now the oldest
    cache.keep('default/p1', 'P1', project('1'));
    cache.keep('default/p9', 'P9', project('9'));
    expect([cache.has('default/p1'), cache.has('default/p2'), cache.has('default/p9')]).toEqual([true, false, true]);
    expect(cache.names['default/p2']).toBe('P2');
  });

  it('a smaller size keeps fewer', () => {
    const cache = new ProjectCache(1);
    cache.keep('default/p1', 'One', project('a'));
    cache.keep('default/p2', 'Two', project('b'));
    expect([cache.has('default/p1'), cache.has('default/p2')]).toEqual([false, true]);
  });
});
