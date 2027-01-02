import { describe, expect, test } from 'vitest';
import {
  columnsOf,
  heightOf,
  rowsOfText,
  visualRows,
  type PaneMetrics,
} from '../../src/lib/reviews/canvas/pane-metrics';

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
});

describe('pane metrics', () => {
  test('a tab should take columns to the next stop', () => {
    expect(columnsOf('\tab', 4)).toBe(6);
    expect(columnsOf('ab\tc', 4)).toBe(5);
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
    expect(
      heightOf({ kind: 'row', id: 'r', path: 'a', row: { kind: 'added', old: null, new: 1, text: 'x'.repeat(25) } }, m),
    ).toBe(60);
  });
});
