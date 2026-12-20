import { describe, expect, it } from 'vitest';
import {
  anyHeld,
  heldCounts,
  heldTotal,
  heldWords,
  holdRead,
  withHeaderOf,
  type HeldCounts,
} from '../../src/lib/reviews/updates';
import type { Chain, PlacedChain, ReviewPageData } from '../../src/lib/reviews/types';
import { chain, pageData } from './review-components.helpers';

// Others' updates to an open review, held behind the toast (lib/reviews/updates.ts, ATM-1140)

const reply = (id: string, body = `Reply ${id}`): Chain['comments'][number] => ({
  id,
  author: 'claude:a',
  at: '2026-11-18T10:00:00Z',
  body,
  resolved: null,
  replies: [],
});
/** `c` with `replies` under its first comment */
const replied = (c: PlacedChain, ...replies: Chain['comments']): PlacedChain => ({
  ...c,
  comments: [{ ...c.comments[0], replies: [...c.comments[0].replies, ...replies] }],
});
const round = (number: number): ReviewPageData['rounds'][number] => ({
  number,
  kind: { kind: 'files' },
  files: [],
  by: 'claude:a',
  at: '2026-11-19',
});

/** A thread an agent started (the fixture's chains are the reader's, Ana's) */
const theirs = (id: string, path: string | null): PlacedChain => {
  const c = chain(id, path);
  return { ...c, comments: [{ ...c.comments[0], author: 'claude:b' }] };
};

const SHOWN = pageData({ chains: [chain('t1', 'src/a.rs'), chain('t2', null)] });
const NONE: HeldCounts = { comments: 0, replies: 0, round: null, changed: 0, files: 0 };
const [A] = SHOWN.view.files;
/** `SHOWN` with its view's files `files` */
const withFiles = (files: ReviewPageData['view']['files'], view: Partial<ReviewPageData['view']> = {}) => ({
  ...SHOWN,
  view: { ...SHOWN.view, ...view, files },
});

describe('what a read brings that the page doesn’t show', () => {
  it.each<[string, ReviewPageData, HeldCounts]>([
    ['nothing', SHOWN, NONE],
    [
      'a new thread and two replies',
      { ...SHOWN, chains: [replied(SHOWN.chains[0], reply('r1'), reply('r2')), SHOWN.chains[1], theirs('t3', null)] },
      { ...NONE, comments: 1, replies: 2 },
    ],
    [
      'the reader’s own thread and reply (by their hand: nothing to hold)',
      { ...SHOWN, chains: [replied(SHOWN.chains[0], { ...reply('r1'), author: 'Ana' }), chain('t3', null)] },
      { ...NONE, changed: 1 },
    ],
    [
      'a comment resolved, and another gone',
      { ...SHOWN, chains: [chain('t1', 'src/a.rs', true)] },
      { ...NONE, changed: 2 },
    ],
    [
      'a comment after a thread’s first (a reply in the thread)',
      {
        ...SHOWN,
        chains: [{ ...SHOWN.chains[0], comments: [...SHOWN.chains[0].comments, reply('r3')] }, SHOWN.chains[1]],
      },
      { ...NONE, replies: 1 },
    ],
    ['a new round', { ...SHOWN, rounds: [...SHOWN.rounds, round(4)] }, { ...NONE, round: 4 }],
    [
      'a file changed, one come and one gone (a live review’s working copy)',
      withFiles([
        { ...A, patch: `${A.patch}+more\n` },
        { ...A, path: 'docs/b.md' },
      ]),
      { ...NONE, files: 2 },
    ],
    ['a file gone', withFiles([]), { ...NONE, files: 1 }],
    ['a new revision of the same change', withFiles([{ ...A, before: 'new-base', after: 'new-head' }]), NONE],
    ['another view’s files (another round, the reader’s choice)', withFiles([], { round: 2 }), NONE],
  ])('%s', (_, read, counts) => {
    expect(heldCounts(SHOWN, read)).toEqual(counts);
  });

  it('counts in words, one or many, and a sum for the header’s mark', () => {
    const counts = { comments: 1, replies: 2, round: 3, changed: 1, files: 2 };
    expect(heldWords(counts)).toBe('2 new replies · 1 comment · 1 comment changed · 2 files changed · round 3');
    expect(heldWords({ ...NONE, comments: 2, replies: 1, files: 1 })).toBe('1 new reply · 2 comments · 1 file changed');
    expect(heldWords(NONE)).toBe('The review changed');
    expect(heldTotal(counts)).toBe(7);
    expect([anyHeld(counts), anyHeld({ ...NONE, files: 1 }), anyHeld(NONE)]).toEqual([true, true, false]);
  });
});

describe('a read arriving while the page shows the review', () => {
  it('bringing nothing new, or only what moves nothing, is shown at once', () => {
    expect(holdRead(SHOWN, SHOWN)).toBeNull();
    const decided: ReviewPageData = { ...SHOWN, review: { ...SHOWN.review, status: 'approved' }, needs_you: false };
    expect(holdRead(SHOWN, decided)).toBeNull();
  });

  it('of another review, is shown at once', () => {
    expect(holdRead(SHOWN, { ...SHOWN, review: { ...SHOWN.review, id: 'r2' } })).toBeNull();
  });

  it('bringing a thread or a round, is held: the page takes its header, what the reader may do and their drafts', () => {
    const read: ReviewPageData = {
      ...SHOWN,
      review: { ...SHOWN.review, status: 'approved' },
      can: { ...SHOWN.can, approve: { ok: false, why: 'approved' } },
      drafts: [],
      chains: [...SHOWN.chains, theirs('t3', 'src/a.rs')],
      rounds: [...SHOWN.rounds, round(4)],
    };
    const held = holdRead(SHOWN, read)!;
    expect(held.held).toBe(read);
    expect(held.counts).toEqual({ ...NONE, comments: 1, round: 4 });
    expect(held.shown.chains).toBe(SHOWN.chains);
    expect(held.shown.rounds).toBe(SHOWN.rounds);
    expect(held.shown.view).toBe(SHOWN.view);
    expect(held.shown).toEqual(withHeaderOf(SHOWN, read));
    expect([held.shown.review.status, held.shown.can.approve.ok, held.shown.drafts]).toEqual(['approved', false, []]);
  });
});
