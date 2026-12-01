import { describe, expect, it } from 'vitest';
import { findAll, matchStarts, normalized, stepped, textIndex } from '../../src/lib/find';

/** An element holding `html`, as a page CompMD drew */
function drawn(html: string): HTMLElement {
  const root = document.createElement('div');
  root.innerHTML = html;
  return root;
}
const texts = (ranges: Range[]) => ranges.map((r) => r.toString());

// ATM-794: what the find bar matches
describe('finding text in a page', () => {
  it('any case, every match on a line, in the order they read; none for no match or an empty query', () => {
    const root = drawn('<p>Alpha beta ALPHA, alpha.</p><p>No more.</p>');
    expect(texts(findAll(root, 'alpha'))).toEqual(['Alpha', 'ALPHA', 'alpha']);
    expect(texts(findAll(root, 'ALPHA'))).toEqual(['Alpha', 'ALPHA', 'alpha']);
    expect(findAll(root, 'gamma')).toEqual([]);
    expect(findAll(root, '')).toEqual([]);
    expect(findAll(root, '   ')).toEqual([]);
  });

  it('across inline elements (a highlighted token, a link) as one run; blocks apart, as words are', () => {
    const code = drawn('<pre><span class="k">const</span> <span class="v">answer</span> = 42;</pre><p>answer</p>');
    expect(texts(findAll(code, 'const answer'))).toEqual(['const answer']);
    expect(texts(findAll(code, 'answer'))).toEqual(['answer', 'answer']);
    // Two words of one token's split: still one word
    expect(texts(findAll(drawn('<p>ans<b>wer</b></p>'), 'answer'))).toEqual(['answer']);
    // The end of one block and the start of the next read with a space between them: never run together
    const two = drawn('<p>one end</p><p>start two</p>');
    expect(findAll(two, 'endstart')).toEqual([]);
    expect(findAll(two, 'end start')).toHaveLength(1);
  });

  it('whitespace in the text and the query is one space; matches never overlap', () => {
    const root = drawn('<p>a  b\n c</p><p>aaaa</p>');
    expect(texts(findAll(root, 'a b c'))).toEqual(['a  b\n c']);
    expect(normalized('  A \n B ')).toBe('a b');
    expect(matchStarts('aaaa', 'aa')).toEqual([0, 2]);
    expect(matchStarts('abc', '')).toEqual([]);
    expect(textIndex(drawn('<p>X</p><p>Y</p>')).text).toBe('x y');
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
