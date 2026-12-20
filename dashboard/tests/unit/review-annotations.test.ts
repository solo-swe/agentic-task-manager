import { describe, expect, it, vi } from 'vitest';
import { annotatedAt, fileAnnotators, hasItems, lineItems } from '../../src/lib/reviews/annotations';
import type { LineAnnotations, ViewFile } from '../../src/lib/reviews/types';

// ATM-1133: what is behind a line, as the review page's buttons show it

const answer: LineAnnotations = {
  lines: [
    {
      line: 4,
      owner: { Task: 'ATM-7' },
      history: [
        { commit: 'a', owner: { Task: 'ATM-7' } },
        { commit: 'b', owner: { Task: 'ATM-3' } },
        { commit: 'c', owner: 'Baseline' },
        { commit: 'd', owner: { Unknown: 'd' } },
      ],
      reviews: [
        { review: 'CR-2', round: 1 },
        { review: 'CR-3', round: 2 },
      ],
      chains: [{ chain: { review: 'CR-2', chain: 'c1' } }, { chain: { review: 'CR-3', chain: 'c4' } }],
    },
    { line: 5, owner: null, history: [], reviews: [], chains: [] },
  ],
  tasks: [{ key: 'ATM-7', name: 'Seven' }],
  reviews: [{ review: 'CR-2', title: 'The second' }],
  comments: [{ review: 'CR-2', chain: 'c1', author: 'Ada', excerpt: 'Is this needed?', resolved: true }],
};

describe('lineItems', () => {
  it('lists the task that wrote a line, then those before it, each once; its rounds; its comments; named as atm named them', () => {
    const items = lineItems(answer, 4);
    expect(items.tasks).toEqual([
      { target: { kind: 'task', key: 'ATM-7' }, label: 'ATM-7', detail: 'Seven' },
      { target: { kind: 'task', key: 'ATM-3' }, label: 'ATM-3', detail: '' },
    ]);
    expect(items.reviews).toEqual([
      { target: { kind: 'review', review: 'CR-2', round: 1 }, label: 'CR-2 round 1', detail: 'The second' },
      { target: { kind: 'review', review: 'CR-3', round: 2 }, label: 'CR-3 round 2', detail: '' },
    ]);
    expect(items.comments).toEqual([
      {
        target: { kind: 'comment', review: 'CR-2', chain: 'c1' },
        label: 'CR-2 c1',
        detail: 'Ada: Is this needed?',
        resolved: true,
      },
      { target: { kind: 'comment', review: 'CR-3', chain: 'c4' }, label: 'CR-3 c4', detail: '', resolved: undefined },
    ]);
    expect(hasItems(items)).toBe(true);
  });

  it('has nothing for a line with nothing behind it, or one the answer doesn’t hold', () => {
    for (const line of [5, 9]) {
      const items = lineItems(answer, line);
      expect(items).toEqual({ tasks: [], reviews: [], comments: [] });
      expect(hasItems(items)).toBe(false);
    }
  });

  it('reads an answer without a history (an older atm’s) as the owner alone', () => {
    const line = { ...answer.lines[0], history: undefined };
    expect(lineItems({ ...answer, lines: [line] }, 4).tasks.map((t) => t.label)).toEqual(['ATM-7']);
  });
});

describe('fileAnnotators', () => {
  it('reads each file’s line at the file’s commit, through the host, and opens through it', async () => {
    const links = { load: vi.fn(async () => answer), open: vi.fn() };
    const files = [
      { path: 'a.md', after: 'c1' },
      { path: 'gone.md', after: null },
    ] as ViewFile[];
    const made = fileAnnotators(files, false, 'range', links);
    expect([...made.keys()]).toEqual(['a.md']);
    expect(await made.get('a.md')!.load(4)).toBe(answer);
    expect(links.load).toHaveBeenCalledWith('a.md', 'c1', 4);
    made.get('a.md')!.open({ kind: 'task', key: 'ATM-7' });
    expect(links.open).toHaveBeenCalledWith({ kind: 'task', key: 'ATM-7' });
    expect([...fileAnnotators(files, false, 'files', links).keys()]).toEqual([]);
  });
});

describe('annotatedAt', () => {
  const file = (after: string | null) => ({ path: 'a.md', after }) as ViewFile;
  it('annotates a commit round at its commit, a live review’s now in the working copy, and no tree', () => {
    for (const kind of ['range', 'commits', 'commit']) expect(annotatedAt(file('c1'), false, kind)).toBe('c1');
    expect(annotatedAt(file('t1'), true, undefined)).toBeNull();
    for (const kind of ['working', 'files', undefined]) expect(annotatedAt(file('t1'), false, kind)).toBeUndefined();
    // A file the round deleted has no new side
    expect(annotatedAt(file(null), false, 'range')).toBeUndefined();
  });
});
