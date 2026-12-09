import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  FIND_CURRENT,
  FIND_HIGHLIGHT,
  findAll,
  markMatches,
  matchStarts,
  normalized,
  stepped,
  textIndex,
} from '../../src/lib/find';
import { fakeTree, type FakeElement } from './dom.fakes';

/** The page CompMD drew, faked (dom.fakes.ts): its nodes as the units read them */
const page = (root: FakeElement) => root as unknown as Node;
const texts = (ranges: Range[]) => ranges.map((r) => r.toString());

// ATM-794: what the find bar matches
describe('finding text in a page', () => {
  it('any case, every match on a line, in the order they read; none for no match or an empty query', () => {
    const root = page(fakeTree((el) => el('div', el('p', 'Alpha beta ALPHA, alpha.'), el('p', 'No more.'))));
    expect(texts(findAll(root, 'alpha'))).toEqual(['Alpha', 'ALPHA', 'alpha']);
    expect(texts(findAll(root, 'ALPHA'))).toEqual(['Alpha', 'ALPHA', 'alpha']);
    expect(findAll(root, 'gamma')).toEqual([]);
    expect(findAll(root, '')).toEqual([]);
    expect(findAll(root, '   ')).toEqual([]);
  });

  it('across inline elements (a highlighted token, a link) as one run; blocks apart, as words are', () => {
    const code = page(
      fakeTree((el) =>
        el('div', el('pre', el('span', 'const'), ' ', el('span', 'answer'), ' = 42;'), el('p', 'answer')),
      ),
    );
    expect(texts(findAll(code, 'const answer'))).toEqual(['const answer']);
    expect(texts(findAll(code, 'answer'))).toEqual(['answer', 'answer']);
    // Two parts of one word split by an element: still one word
    expect(texts(findAll(page(fakeTree((el) => el('div', el('p', 'ans', el('b', 'wer'))))), 'answer'))).toEqual([
      'answer',
    ]);
    // The end of one block and the start of the next read with a space between them: never run together
    const two = page(fakeTree((el) => el('div', el('p', 'one end'), el('p', 'start two'))));
    expect(findAll(two, 'endstart')).toEqual([]);
    expect(texts(findAll(two, 'end start'))).toHaveLength(1);
  });

  it('whitespace in the text and the query is one space; matches never overlap', () => {
    const root = page(fakeTree((el) => el('div', el('p', 'a  b\n c'), el('p', 'aaaa'))));
    expect(texts(findAll(root, 'a b c'))).toEqual(['a  b\n c']);
    expect(normalized('  A \n B ')).toBe('a b');
    expect(matchStarts('aaaa', 'aa')).toEqual([0, 2]);
    expect(matchStarts('abc', '')).toEqual([]);
    expect(textIndex(page(fakeTree((el) => el('div', el('p', 'X'), el('p', 'Y')))))).toMatchObject({ text: 'x y' });
  });

  it('the index: leading whitespace dropped, one space between blocks even when a block ends with one', () => {
    const index = textIndex(page(fakeTree((el) => el('div', el('p', '  lead '), el('p', 'next')))));
    expect(index.text).toBe('lead next');
    expect(index.where).toHaveLength(index.text.length);
    // An empty page reads as nothing
    expect(textIndex(page(fakeTree((el) => el('div'))))).toEqual({ text: '', where: [] });
  });

  it('next and previous go round, from the last to the first and back; nothing with no match', () => {
    expect(stepped(-1, 3, 1)).toBe(0);
    expect(stepped(-1, 3, -1)).toBe(2);
    expect(stepped(0, 3, 1)).toBe(1);
    expect(stepped(2, 3, 1)).toBe(0);
    expect(stepped(0, 3, -1)).toBe(2);
    expect(stepped(0, 0, 1)).toBe(-1);
  });
});

describe('markMatches', () => {
  /** The browser's Custom Highlight API, faked: the highlights by name, each with its ranges */
  class FakeHighlight {
    readonly ranges: unknown[];
    constructor(...ranges: unknown[]) {
      this.ranges = ranges;
    }
  }
  const highlights = () => {
    const shown = new Map<string, FakeHighlight>();
    vi.stubGlobal('CSS', { highlights: shown });
    vi.stubGlobal('Highlight', FakeHighlight);
    return shown;
  };
  const ranges = ['r0', 'r1', 'r2'] as unknown as Range[];

  afterEach(() => vi.unstubAllGlobals());

  it('marks every match, the current one apart', () => {
    const shown = highlights();
    markMatches(ranges, 1);
    expect(shown.get(FIND_HIGHLIGHT)?.ranges).toEqual(['r0', 'r2']);
    expect(shown.get(FIND_CURRENT)?.ranges).toEqual(['r1']);
  });

  it('no current one (-1): every match marked alike, and the current mark gone', () => {
    const shown = highlights();
    markMatches(ranges, 0);
    markMatches(ranges, -1);
    expect(shown.get(FIND_HIGHLIGHT)?.ranges).toEqual(['r0', 'r1', 'r2']);
    expect(shown.has(FIND_CURRENT)).toBe(false);
  });

  it('no matches: no marks at all', () => {
    const shown = highlights();
    markMatches(ranges, 0);
    markMatches([], -1);
    expect(shown.size).toBe(0);
  });

  it('a browser without the Custom Highlight API, or no browser: nothing, and no error', () => {
    vi.stubGlobal('CSS', {});
    expect(() => markMatches(ranges, 0)).not.toThrow();
    vi.stubGlobal('CSS', undefined);
    expect(() => markMatches(ranges, 0)).not.toThrow();
  });
});
