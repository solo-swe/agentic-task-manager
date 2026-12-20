import { describe, expect, it } from 'vitest';
import { foldsFor, ThreadFolds } from '../../src/lib/reviews/thread-folds.svelte';
import type { Chain } from '../../src/lib/reviews/types';

// ATM-1137 (ATM-984): which threads the sidebar shows collapsed, as the reader left them, per review
const thread = (id: string, resolved: boolean | null): Chain => ({
  id,
  anchor: { round: 1, path: 'a.rs', side: 'new', lines: [1, 1], quote: null },
  comments: [{ id: `c-${id}`, author: 'ana', at: '', body: '', resolved, replies: [] }],
});

describe('the threads’ folds', () => {
  const open = thread('open', false);
  const resolved = thread('resolved', true);
  const poke = thread('poke', null);

  it('a resolved thread starts collapsed, an open one, or a poke, expanded', () => {
    const folds = new ThreadFolds();
    expect([open, resolved, poke].map((c) => folds.collapsed(c))).toEqual([false, true, false]);
  });

  it('a toggled thread stays as the reader left it, whatever it starts as; opening one opens it', () => {
    const folds = new ThreadFolds();
    folds.toggle(open);
    folds.toggle(resolved);
    expect([folds.collapsed(open), folds.collapsed(resolved)]).toEqual([true, false]);
    folds.toggle(open);
    expect(folds.collapsed(open)).toBe(false);
    folds.toggle(open);
    folds.open(open);
    folds.open(resolved);
    expect([folds.collapsed(open), folds.collapsed(resolved)]).toEqual([false, false]);
  });

  it('collapse all and expand all, of the threads given only', () => {
    const folds = new ThreadFolds();
    folds.setAll([open, poke], true);
    expect([open, resolved, poke].map((c) => folds.collapsed(c))).toEqual([true, true, true]);
    folds.setAll([resolved, poke], false);
    expect([open, resolved, poke].map((c) => folds.collapsed(c))).toEqual([true, false, false]);
    folds.setAll([], true);
    expect(folds.collapsed(resolved)).toBe(false);
  });

  it('each review its own, the same ones each time it is asked for', () => {
    const one = foldsFor('CR-folds-1');
    one.toggle(open);
    expect(foldsFor('CR-folds-1')).toBe(one);
    expect(foldsFor('CR-folds-1').collapsed(open)).toBe(true);
    expect(foldsFor('CR-folds-2').collapsed(open)).toBe(false);
  });
});
