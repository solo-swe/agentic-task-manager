import { describe, expect, test } from 'vitest';
import type { PaneItem } from '../../src/lib/reviews/canvas/pane-items';
import type { PaneMetrics } from '../../src/lib/reviews/canvas/pane-metrics';
import {
  allText,
  offsetAt,
  pointNear,
  wordAt,
  selectedSpans,
  selectedText,
  type TextSelection,
} from '../../src/lib/reviews/canvas/pane-select';

const metrics = (wrap = false): PaneMetrics => ({
  lineHeight: 20,
  charWidth: 10,
  headHeight: 36,
  foldHeight: 24,
  gapHeight: 16,
  gutterWidth: 80,
  textWidth: 100,
  wrap,
  tabSize: 4,
  widthOf: (cluster) => (/\p{Script=Han}/u.test(cluster) ? 20 : 10),
});

const head = (path: string): PaneItem => ({ kind: 'head', id: `${path}#head`, path });
const gap = (path: string): PaneItem => ({ kind: 'gap', id: `${path}#gap`, path });
const line = (path: string, n: number, text: string): Extract<PaneItem, { kind: 'row' }> => ({
  kind: 'row',
  id: `${path}#n${n}`,
  path,
  row: { kind: 'context', old: n, new: n, text },
});

const items: PaneItem[] = [
  head('a'),
  line('a', 1, 'alpha beta'),
  line('a', 2, '\tgamma'),
  line('a', 3, 'x'.repeat(15)),
  gap('a'),
  head('b'),
  line('b', 1, 'delta'),
  gap('b'),
];
const sel = (anchor: [string, number], focus: [string, number]): TextSelection => ({
  anchor: { id: anchor[0], offset: anchor[1] },
  focus: { id: focus[0], offset: focus[1] },
});

describe('a press in a line’s text', () => {
  test.each([
    ['before the middle of a character', 14, 1],
    ['past the middle of a character', 16, 2],
    ['past the end of the line', 500, 10],
    ['at the left edge', -5, 0],
  ])('%s should be at the offset nearest it', (_, x, offset) => {
    expect(offsetAt('alpha beta', x, 5, metrics())).toBe(offset);
  });

  test('on a wrapped line’s second row should count from that row', () => {
    expect(offsetAt('x'.repeat(15), 24, 25, metrics(true))).toBe(12);
  });

  test('on a tab should be at the tab', () => {
    expect(offsetAt('\tgamma', 24, 5, metrics())).toBe(0);
    expect(offsetAt('\tgamma', 44, 5, metrics())).toBe(1);
  });

  test('past wide characters should count them by their width', () => {
    expect(offsetAt('漢漢x', 44, 5, metrics())).toBe(2);
    expect(offsetAt('漢漢x', 9, 5, metrics())).toBe(0);
    expect(offsetAt('漢漢x', 11, 5, metrics())).toBe(1);
  });

  test('on an empty line should be its start', () => {
    expect(offsetAt('', 40, 5, metrics())).toBe(0);
  });
});

describe('a press on something other than a line', () => {
  test('on a file’s head should be the start of its first line', () => {
    expect(pointNear(items, 5)).toEqual({ id: 'b#n1', offset: 0 });
  });

  test('on a gap should be the end of the line before it', () => {
    expect(pointNear(items, 4)).toEqual({ id: 'a#n3', offset: 15 });
  });

  test('on a line should be its start', () => {
    expect(pointNear(items, 2)).toEqual({ id: 'a#n2', offset: 0 });
  });

  test('with no line that way should be none', () => {
    expect(pointNear([head('z'), gap('z')], 0)).toBeNull();
  });
});

describe('the text selected', () => {
  test('within a line should be that part of it', () => {
    expect(selectedText(items, sel(['a#n1', 6], ['a#n1', 10]))).toBe('beta');
  });

  test('dragged backward should be the same text', () => {
    expect(selectedText(items, sel(['a#n1', 10], ['a#n1', 6]))).toBe('beta');
  });

  test('over lines should keep their tabs and break only between lines', () => {
    expect(selectedText(items, sel(['a#n1', 6], ['a#n3', 15]))).toBe(`beta\n\tgamma\n${'x'.repeat(15)}`);
  });

  test('over two files should leave their heads and gaps out', () => {
    expect(selectedText(items, sel(['a#n3', 13], ['b#n1', 2]))).toBe('xx\nde');
  });

  test.each([
    ['nothing selected', null],
    ['a selection whose rows are gone', sel(['z#n1', 0], ['z#n1', 3])],
  ])('with %s should be empty', (_, s) => {
    expect(selectedText(items, s)).toBe('');
  });
});

describe('what a selection draws on a line', () => {
  const spans = (s: TextSelection, i: number, wrap = false) =>
    selectedSpans(items, s, items[i] as Extract<PaneItem, { kind: 'row' }>, metrics(wrap));

  test('within it should cover its characters', () => {
    expect(spans(sel(['a#n1', 6], ['a#n1', 10]), 1)).toEqual([{ row: 0, x: 60, width: 40 }]);
  });

  test('running on past it should cover one column more, for its line break', () => {
    expect(spans(sel(['a#n1', 6], ['a#n2', 2]), 1)).toEqual([{ row: 0, x: 60, width: 50 }]);
  });

  test('over a wrapped line should cover each of its rows', () => {
    expect(spans(sel(['a#n3', 5], ['a#n3', 12]), 3, true)).toEqual([
      { row: 0, x: 50, width: 50 },
      { row: 1, x: 0, width: 20 },
    ]);
  });

  test('of a tab should cover all its spaces', () => {
    expect(spans(sel(['a#n2', 0], ['a#n2', 1]), 2)).toEqual([{ row: 0, x: 0, width: 40 }]);
  });

  test('outside it should be nothing', () => {
    expect(spans(sel(['a#n1', 0], ['a#n1', 3]), 6)).toEqual([]);
  });
});

describe('a double click', () => {
  test.each<[string, string, number, [number, number]]>([
    ['in a word should pick the word', 'let value_1 = 2;', 6, [4, 11]],
    ['on its first letter should pick it too', 'let value_1 = 2;', 4, [4, 11]],
    ['in spaces should pick the run of spaces', 'a   b', 2, [1, 4]],
    ['on a sign should pick the sign alone', 'a == b', 2, [2, 3]],
    ['in letters of another script should pick them', 'x = 名前;', 5, [4, 6]],
    ['past the line’s end should pick its last word', 'alpha', 9, [0, 5]],
    ['on an empty line should pick nothing', '', 0, [0, 0]],
  ])('%s', (_, text, offset, word) => {
    expect(wordAt(text, offset)).toEqual(word);
  });
});

describe('everything selected', () => {
  test('should run from the first line’s start to the last line’s end', () => {
    expect(allText(items)).toEqual({ anchor: { id: 'a#n1', offset: 0 }, focus: { id: 'b#n1', offset: 5 } });
  });

  test('with no line should be nothing', () => {
    expect(allText([head('a'), gap('a')])).toBeNull();
  });
});
