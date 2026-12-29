import { describe, expect, it } from 'vitest';
import { linkPath, THREAD_LINK_INSET, type Box, type LinkEnds } from '../../src/lib/reviews/thread-link';

const box = (left: number, top: number, right: number, bottom: number): Box => ({ left, top, right, bottom });

const ends = (over: Partial<LinkEnds> = {}): LinkEnds => ({
  origin: box(100, 50, 1300, 850),
  diffs: box(400, 90, 1000, 850),
  threads: box(1005, 50, 1300, 850),
  mark: box(420, 300, 436, 316),
  thread: box(1010, 500, 1290, 600),
  ...over,
});

describe('linkPath', () => {
  it('runs under the mark’s line to the diffs’ edge, then curves into the thread near its top', () => {
    const top = 500 + THREAD_LINK_INSET - 50;
    expect(linkPath(ends())).toBe(`M 336 266 H 900 C 905 266, 905 ${top}, 910 ${top}`);
  });

  it('meets a short thread at its middle', () => {
    expect(linkPath(ends({ thread: box(1010, 500, 1290, 510) }))).toMatch(/, 910 455$/);
  });

  it.each([
    ['the mark above the diffs', { mark: box(420, 60, 436, 80) }],
    ['the mark below them', { mark: box(420, 860, 436, 876) }],
    ['the thread above the threads', { thread: box(1010, 0, 1290, 30) }],
    ['the thread below them', { thread: box(1010, 860, 1290, 960) }],
    ['the mark scrolled sideways past the diffs’ edge', { mark: box(1004, 300, 1020, 316) }],
    ['the thread left of the diffs’ edge', { thread: box(900, 500, 1290, 600) }],
  ])('draws nothing with %s', (_, over) => {
    expect(linkPath(ends(over))).toBeNull();
  });

  it('draws at the panes’ very edges', () => {
    expect(linkPath(ends({ mark: box(420, 74, 436, 90) }))).not.toBeNull();
    expect(linkPath(ends({ thread: box(1010, 850 - THREAD_LINK_INSET, 1290, 900) }))).not.toBeNull();
  });
});
