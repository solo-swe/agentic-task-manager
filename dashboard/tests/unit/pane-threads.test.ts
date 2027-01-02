import { describe, expect, test } from 'vitest';
import type { UnifiedRow } from '../../src/lib/reviews/diff';
import type { PaneItem } from '../../src/lib/reviews/canvas/pane-items';
import { chainRows, foldsOverThreads, threadPlaces } from '../../src/lib/reviews/canvas/pane-threads';
import type { Chain } from '../../src/lib/reviews/types';

const row = (path: string, id: string, r: UnifiedRow): PaneItem => ({ kind: 'row', id: `${path}#${id}`, path, row: r });
const context = (path: string, n: number, old = n) =>
  row(path, `n${n}`, { kind: 'context', old, new: n, text: `c${n}` });
const added = (path: string, n: number) => row(path, `n${n}`, { kind: 'added', old: null, new: n, text: `a${n}` });
const removed = (path: string, n: number) => row(path, `o${n}-`, { kind: 'removed', old: n, new: null, text: `r${n}` });
const fold = (path: string, newFrom: number, oldFrom: number, count: number): PaneItem => ({
  kind: 'fold',
  id: `${path}#fold${newFrom}`,
  path,
  fold: { oldFrom, newFrom, count },
});
const chain = (id: string, path: string, side: 'old' | 'new', lines: [number, number] | null): Chain =>
  ({ id, anchor: { path, side, lines }, comments: [] }) as unknown as Chain;

const items: PaneItem[] = [
  context('a', 1),
  removed('a', 2),
  added('a', 2),
  added('a', 3),
  context('a', 4, 3),
  context('b', 1),
  context('b', 2),
];

describe('threads placed on the rows', () => {
  test('a thread on new lines should tint each and start at its first', () => {
    const t = chain('t1', 'a', 'new', [2, 3]);
    const places = threadPlaces(items, new Map([['a', [t]]]));
    expect([...places.anchored]).toEqual(['a#n2', 'a#n3']);
    expect(places.starts).toEqual(new Map([['a#n2', [t]]]));
  });

  test('a thread on old lines should go by the old numbers, not the new', () => {
    const t = chain('t1', 'a', 'old', [2, 3]);
    const places = threadPlaces(items, new Map([['a', [t]]]));
    expect([...places.anchored]).toEqual(['a#o2-', 'a#n4']);
    expect([...places.starts.keys()]).toEqual(['a#o2-']);
  });

  test('two threads starting on one line should both be at it, in order', () => {
    const [t1, t2] = [chain('t1', 'b', 'new', [1, 1]), chain('t2', 'b', 'new', [1, 2])];
    const places = threadPlaces(items, new Map([['b', [t1, t2]]]));
    expect(places.starts.get('b#n1')).toEqual([t1, t2]);
    expect([...places.anchored]).toEqual(['b#n1', 'b#n2']);
  });

  test('a thread on a whole file, or on another file, should be on no row', () => {
    const places = threadPlaces(items, new Map([['a', [chain('t1', 'a', 'new', null)]]]));
    expect(places.anchored.size + places.starts.size).toBe(0);
    expect(threadPlaces(items, new Map([['c', [chain('t2', 'c', 'new', [1, 1])]]])).anchored.size).toBe(0);
  });
});

describe('the rows of one thread', () => {
  test('should be its lines in its own file', () => {
    expect([...chainRows(items, chain('t1', 'b', 'new', [2, 2]))]).toEqual(['b#n2']);
  });

  test('with no thread or no lines should be none', () => {
    expect(chainRows(items, null).size).toBe(0);
    expect(chainRows(items, chain('t1', 'a', 'new', null)).size).toBe(0);
  });
});

describe('folds over threads', () => {
  const folded: PaneItem[] = [fold('a', 1, 1, 10), added('a', 11), fold('a', 12, 11, 5)];

  test.each<[string, Chain, [string, number[]][]]>([
    ['a thread inside a fold should open it', chain('t', 'a', 'new', [3, 4]), [['a', [1]]]],
    ['a thread reaching into a fold should open it', chain('t', 'a', 'new', [11, 12]), [['a', [12]]]],
    ['a thread on old lines should go by the fold’s old lines', chain('t', 'a', 'old', [15, 15]), [['a', [12]]]],
    ['a thread between folds should open none', chain('t', 'a', 'new', [11, 11]), []],
    ['a thread on a whole file should open none', chain('t', 'a', 'new', null), []],
  ])('%s', (_, t, open) => {
    const folds = foldsOverThreads(folded, new Map([['a', [t]]]));
    expect([...folds].map(([path, keys]) => [path, [...keys]])).toEqual(open);
  });
});
