import { describe, expect, test, vi } from 'vitest';
import {
  heightOf,
  lineWidth,
  measuredWidths,
  rowsOfText,
  sideMetrics,
  sideways,
  sideX,
  visualRows,
  type PaneMetrics,
} from '../../src/lib/reviews/canvas/pane-metrics';

describe('widths measured', () => {
  test('should ask for each cluster once', () => {
    const measure = vi.fn((cluster: string) => cluster.length * 7);
    const widthOf = measuredWidths(measure);
    expect([widthOf('ab'), widthOf('ab'), widthOf('c')]).toEqual([14, 14, 7]);
    expect(measure).toHaveBeenCalledTimes(2);
  });
});

const metrics = (wrap: boolean): PaneMetrics => ({
  lineHeight: 20,
  charWidth: 10,
  headHeight: 36,
  foldHeight: 24,
  gapHeight: 16,
  gutterWidth: 80,
  textWidth: 100,
  wrap,
  tabSize: 4,
  widthOf: (cluster) => (/\p{Extended_Pictographic}|\p{Script=Han}/u.test(cluster) ? 20 : 10),
});

describe('pane metrics', () => {
  test('a tab should take columns to the next stop', () => {
    expect(rowsOfText('\tab', metrics(false))).toEqual(['    ab']);
    expect(rowsOfText('ab\tc', metrics(false))).toEqual(['ab  c']);
  });

  describe('a line of more than plain characters, wrapped', () => {
    const row = (text: string) =>
      ({ kind: 'row', id: 'r', path: 'a', row: { kind: 'added', old: null, new: 1, text } }) as const;

    test.each([
      ['emoji, two columns each', '😀'.repeat(15), Array(3).fill('😀'.repeat(5))],
      ['Chinese, two columns each', '漢'.repeat(15), Array(3).fill('漢'.repeat(5))],
      [
        'accents written as their own character, taking none',
        'e\u0301'.repeat(15),
        ['e\u0301'.repeat(10), 'e\u0301'.repeat(5)],
      ],
      ['an emoji made of several, whole', 'x'.repeat(9) + '👨‍👩‍👧', ['x'.repeat(9), '👨‍👩‍👧']],
    ])('of %s should be cut between them at their width, and as tall as its rows', (_, text, rows) => {
      expect(rowsOfText(text, metrics(true))).toEqual(rows);
      expect(heightOf(row(text), metrics(true))).toBe(rows.length * 20);
    });

    test('a tab after a wide character should go to the stop after its width', () => {
      expect(rowsOfText('漢\tx', metrics(true))).toEqual(['漢  x']);
    });

    test('unwrapped should be one row, whole', () => {
      expect(rowsOfText('漢'.repeat(15), metrics(false))).toEqual(['漢'.repeat(15)]);
    });
  });

  describe('a line', () => {
    test('unwrapped should take one row however long', () => {
      expect(visualRows('x'.repeat(500), metrics(false))).toBe(1);
    });

    test('wrapped should take as many rows as its columns fill', () => {
      expect(visualRows('x'.repeat(10), metrics(true))).toBe(1);
      expect(visualRows('x'.repeat(11), metrics(true))).toBe(2);
      expect(visualRows('x'.repeat(30), metrics(true))).toBe(3);
    });

    test('empty should take one row', () => {
      expect(visualRows('', metrics(true))).toBe(1);
    });
  });

  describe('a line drawn', () => {
    test('wrapped should be cut every row’s columns, its tabs spaces, as many rows as it takes', () => {
      expect(rowsOfText('\t' + 'x'.repeat(16), metrics(true))).toEqual(['    xxxxxx', 'xxxxxxxxxx']);
      expect(rowsOfText('x'.repeat(30), metrics(true))).toHaveLength(visualRows('x'.repeat(30), metrics(true)));
    });

    test('unwrapped should be one row, whole', () => {
      expect(rowsOfText('x'.repeat(30), metrics(false))).toEqual(['x'.repeat(30)]);
    });

    test('empty should be one empty row', () => {
      expect(rowsOfText('', metrics(true))).toEqual(['']);
    });
  });

  test('each item should be as tall as its kind says', () => {
    const m = metrics(true);
    expect(heightOf({ kind: 'head', id: 'h', path: 'a' }, m)).toBe(36);
    expect(heightOf({ kind: 'gap', id: 'g', path: 'a' }, m)).toBe(16);
    expect(heightOf({ kind: 'fold', id: 'f', path: 'a', fold: { oldFrom: 1, newFrom: 1, count: 9 } }, m)).toBe(24);
    expect(heightOf({ kind: 'pending', id: 'p', path: 'a', lines: 7 }, m)).toBe(140);
    expect(heightOf({ kind: 'binary', id: 'b', path: 'a', image: false }, m)).toBe(40);
    expect(heightOf({ kind: 'binary', id: 'b', path: 'a', image: true }, m)).toBe(240);
    expect(
      heightOf({ kind: 'row', id: 'r', path: 'a', row: { kind: 'added', old: null, new: 1, text: 'x'.repeat(25) } }, m),
    ).toBe(60);
  });

  describe('sideways', () => {
    test('a line should be as wide as its cells, tabs and wide characters at their widths', () => {
      expect(lineWidth('\tab', metrics(true))).toBe(60);
      expect(lineWidth('名x', metrics(false))).toBe(30);
      expect(lineWidth('', metrics(false))).toBe(0);
    });

    test.each<[string, string[], boolean, number]>([
      ['should be the widest line past the text’s width', ['x'.repeat(5), 'x'.repeat(14)], false, 40],
      ['with every line fitting should be none', ['x'.repeat(10)], false, 0],
      ['wrapped should be none', ['x'.repeat(40)], true, 0],
      ['with no lines should be none', [], false, 0],
    ])('how far the lines scroll %s', (_, texts, wrap, far) => {
      expect(sideways(texts, metrics(wrap))).toBe(far);
    });
  });

  describe('split view', () => {
    const line = (column: 'old' | 'new', text: string) =>
      ({ kind: 'row', id: column, path: 'a', column, row: { kind: 'context', old: 1, new: null, text } }) as const;
    const pair = (old: string | null, added: string | null) =>
      ({
        kind: 'pair',
        id: 'p',
        path: 'a',
        old: old === null ? null : line('old', old),
        new: added === null ? null : line('new', added),
      }) as const;

    test('a column should be half the pane, its gutter room for one number', () => {
      const side = sideMetrics(metrics(true));
      expect([side.gutterWidth, side.textWidth, side.marksWidth]).toEqual([44, 42, 0]);
      expect([sideX(metrics(true), 'old'), sideX(metrics(true), 'new')]).toEqual([0, 90]);
    });

    test('with Annotations’ room in the gutter, a column’s gutter should not take it', () => {
      expect(sideMetrics({ ...metrics(true), gutterWidth: 176, marksWidth: 96 }).gutterWidth).toBe(44);
    });

    test.each<[string, string | null, string | null, boolean, number]>([
      ['wrapped, should be as tall as its taller side', 'x'.repeat(9), 'xx', true, 60],
      ['wrapped, with one side empty, as tall as the other', null, 'x'.repeat(5), true, 40],
      ['unwrapped, should be one row', 'x'.repeat(90), 'x'.repeat(90), false, 20],
    ])('a row %s', (_, old, added, wrap, height) => {
      expect(heightOf(pair(old, added), metrics(wrap))).toBe(height);
    });
  });
});
