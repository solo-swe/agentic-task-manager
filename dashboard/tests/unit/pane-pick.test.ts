import { describe, expect, test } from 'vitest';
import type { UnifiedRow } from '../../src/lib/reviews/diff';
import type { PaneItem } from '../../src/lib/reviews/canvas/pane-items';
import { pickAt, pickedRows, reach, selectionOf, type PanePick } from '../../src/lib/reviews/canvas/pane-pick';

const head = (path: string): PaneItem => ({ kind: 'head', id: `${path}#head`, path });
const row = (path: string, id: string, r: UnifiedRow): PaneItem => ({ kind: 'row', id: `${path}#${id}`, path, row: r });
const context = (path: string, n: number) => row(path, `n${n}`, { kind: 'context', old: n, new: n, text: `c${n}` });
const added = (path: string, n: number) => row(path, `n${n}`, { kind: 'added', old: null, new: n, text: `a${n}` });
const removed = (path: string, n: number) => row(path, `o${n}-`, { kind: 'removed', old: n, new: null, text: `r${n}` });
const fold = (path: string): PaneItem => ({
  kind: 'fold',
  id: `${path}#fold9`,
  path,
  fold: { oldFrom: 4, newFrom: 4, count: 5 },
});

const items: PaneItem[] = [
  head('a'),
  context('a', 1),
  removed('a', 2),
  added('a', 2),
  added('a', 3),
  fold('a'),
  context('a', 9),
  head('b'),
  context('b', 1),
];
const pickOf = (path: string, anchor: string, focus = anchor): PanePick => ({
  path,
  anchor: `${path}#${anchor}`,
  focus: `${path}#${focus}`,
});

describe('a press', () => {
  test('on a row should pick that row alone', () => {
    expect(pickAt(items[1])).toEqual(pickOf('a', 'n1'));
  });

  test.each([
    ['a file’s head', 0],
    ['a fold', 5],
  ])('on %s should pick nothing', (_, i) => {
    expect(pickAt(items[i])).toBeNull();
  });
});

describe('a drag reaching', () => {
  test('a row of the same file should move the pick’s end there', () => {
    expect(reach(items, pickOf('a', 'n1'), 'a#n3')).toEqual(pickOf('a', 'n1', 'n3'));
  });

  test('a fold should end on the nearest row', () => {
    expect(reach(items, pickOf('a', 'n1'), 'a#fold9').focus).toBe('a#n3');
  });

  test('into the next file should stop at its own file’s last row', () => {
    expect(reach(items, pickOf('a', 'n1'), 'b#n1').focus).toBe('a#n9');
  });

  test('above its file should stop at its first row', () => {
    expect(reach(items, pickOf('b', 'n1'), 'a#n2').focus).toBe('b#n1');
  });

  test('the row it already ends on should keep the same pick', () => {
    const p = pickOf('a', 'n1', 'n3');
    expect(reach(items, p, 'a#n3')).toBe(p);
  });

  test('an item no longer there should keep the pick', () => {
    const p = pickOf('a', 'n1');
    expect(reach(items, p, 'gone')).toBe(p);
  });
});

describe('the rows picked', () => {
  test('downward should be the rows between, top to bottom, folds left out', () => {
    expect(pickedRows(items, pickOf('a', 'n3', 'n9')).map((r) => r.id)).toEqual(['a#n3', 'a#n9']);
  });

  test('upward should be the same rows, top to bottom', () => {
    expect(pickedRows(items, pickOf('a', 'n3', 'n1')).map((r) => r.id)).toEqual(['a#n1', 'a#o2-', 'a#n2', 'a#n3']);
  });

  test.each([
    ['no pick', null],
    ['a pick whose rows are gone', pickOf('z', 'n1')],
  ])('with %s should be none', (_, p) => {
    expect(pickedRows(items, p)).toEqual([]);
  });
});

describe('the lines a pick names', () => {
  test('from a context row should be on the new side, the removed rows left out', () => {
    expect(selectionOf(pickedRows(items, pickOf('a', 'n1', 'n3')))).toEqual({
      side: 'new',
      lines: [1, 3],
      quote: 'c1\na2\na3',
    });
  });

  test('from a removed row should be on the old side, the added rows left out', () => {
    expect(selectionOf(pickedRows(items, pickOf('a', 'o2-', 'n3')))).toEqual({
      side: 'old',
      lines: [2, 2],
      quote: 'r2',
    });
  });

  test('of no rows should be none', () => {
    expect(selectionOf([])).toBeNull();
  });
});
