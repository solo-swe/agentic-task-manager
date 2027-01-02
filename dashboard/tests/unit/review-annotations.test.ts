import { describe, expect, it, vi } from 'vitest';
import { annotatedAt, annotationReach, fileAnnotators, hasItems, lineItems } from '../../src/lib/reviews/annotations';
import type { LineAnnotations, ViewFile } from '$generated/api';

const answer: LineAnnotations = {
  lines: [
    {
      line: 4,
      origin: { commit: 'a', path: 'a.md', line: 4 },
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
      chains: [
        { chain: { review: 'CR-2', chain: 'c1' }, version: { kind: 'current' } },
        { chain: { review: 'CR-3', chain: 'c4' }, version: { kind: 'earlier', changed_by: 'b' } },
      ],
    },
    { line: 5, origin: null, owner: null, history: [], reviews: [], chains: [] },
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
});

describe('fileAnnotators', () => {
  it('reads each file’s line at the file’s commit, through the host, and opens through it', async () => {
    const links = { load: vi.fn(async () => answer), open: vi.fn() };
    const files = [
      { path: 'a.md', after: 't1', annotated_at: 'c1' },
      { path: 'gone.md', after: null, annotated_at: null },
      { path: 'draft.md', after: 't2', annotated_at: null },
    ] as ViewFile[];
    const made = fileAnnotators(files, false, links);
    expect([...made.keys()]).toEqual(['a.md']);
    expect(await made.get('a.md')!.load(4)).toBe(answer);
    expect(links.load).toHaveBeenCalledWith('a.md', 'c1', 4);
    made.get('a.md')!.open({ kind: 'task', key: 'ATM-7' });
    expect(links.open).toHaveBeenCalledWith({ kind: 'task', key: 'ATM-7' });
  });

  it('in Rendered view annotates the files still shown as source, not the rendered documents', () => {
    const links = { load: vi.fn(async () => answer), open: vi.fn() };
    const files = [
      { path: 'docs/a.md', after: 't1', annotated_at: 'c1' },
      { path: 'src/b.rs', after: 't1', annotated_at: 'c1' },
    ] as ViewFile[];
    expect([...fileAnnotators(files, false, links, true).keys()]).toEqual(['src/b.rs']);
    expect([...fileAnnotators(files, false, links, false).keys()]).toEqual(['docs/a.md', 'src/b.rs']);
  });
});

describe('annotationReach', () => {
  const at = (path: string, commit: string | null) => ({ path, after: 't1', annotated_at: commit }) as ViewFile;
  it.each([
    ['code only, in Rendered view', [at('src/b.rs', 'c1')], false, true, 'lines'],
    ['code and a document, in Rendered view', [at('docs/a.md', 'c1'), at('src/b.rs', 'c1')], false, true, 'lines'],
    ['documents only, in Source view', [at('docs/a.md', 'c1')], false, false, 'lines'],
    [
      'documents only, in Rendered view',
      [at('docs/a.md', 'c1'), at('README.markdown', 'c1')],
      false,
      true,
      'rendered-only',
    ],
    ['a round of files, no commit', [at('src/b.rs', null)], false, false, 'no-commit'],
    ['no files', [], false, false, 'no-commit'],
    ['a live review’s now, in the working copy', [at('src/b.rs', null)], true, false, 'lines'],
  ] as const)('%s reaches %s', (_, files, now, rendered, expected) => {
    expect(annotationReach(files, now, rendered)).toBe(expected);
  });
});

describe('annotatedAt', () => {
  const file = (after: string | null, at: string | null) => ({ path: 'a.md', after, annotated_at: at }) as ViewFile;
  it('annotates at the commit atm serves, never the tree the side is read from', () => {
    expect(annotatedAt(file('t1', 'c1'), false)).toBe('c1');
  });
  it('annotates a live review’s now in the working copy', () => {
    expect(annotatedAt(file('t1', null), true)).toBeNull();
  });
  it('annotates nothing where atm serves no commit: a working or files round, a file deleted', () => {
    expect(annotatedAt(file('t1', null), false)).toBeUndefined();
    expect(annotatedAt(file(null, null), false)).toBeUndefined();
  });
});
