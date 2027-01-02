import { describe, expect, test } from 'vitest';
import type { UnifiedRow } from '../../src/lib/reviews/diff';
import type { PaneItem, RowItem } from '../../src/lib/reviews/canvas/pane-items';
import { jumpTargets, nextTarget } from '../../src/lib/reviews/canvas/pane-jump';

const head = (path: string): PaneItem => ({ kind: 'head', id: `${path}#head`, path });
const row = (path: string, id: string, kind: UnifiedRow['kind']): RowItem => ({
  kind: 'row',
  id: `${path}#${id}`,
  path,
  row: { kind, old: 1, new: 1, text: id },
});
const pending = (path: string): PaneItem => ({ kind: 'pending', id: `${path}#pending`, path, lines: 3 });

const items: PaneItem[] = [
  head('a'),
  row('a', 'c1', 'context'),
  row('a', 'r2', 'removed'),
  row('a', 'a2', 'added'),
  row('a', 'c3', 'context'),
  row('a', 'a4', 'added'),
  head('b'),
  row('b', 'a1', 'added'),
  head('c'),
  pending('c'),
  head('d'),
  pending('d'),
];
const indexOf = new Map(items.map((item, i) => [item.id, i]));

describe('what a jump lands on', () => {
  test('between changes should be each run’s first line, a run not crossing files, and each file not come yet', () => {
    expect(jumpTargets(items, 'change', new Set(), new Set())).toEqual([
      'a#r2',
      'a#a4',
      'b#a1',
      'c#pending',
      'd#pending',
    ]);
  });

  test('between changes in split view should count a row changed on either side', () => {
    const old = row('s', 'o', 'removed');
    const pair: PaneItem = { kind: 'pair', id: 's#n1', path: 's', old, new: null };
    const same: PaneItem = {
      kind: 'pair',
      id: 's#n2',
      path: 's',
      old: row('s', 'x', 'context'),
      new: row('s', 'y', 'context'),
    };
    expect(jumpTargets([head('s'), same, pair], 'change', new Set(), new Set())).toEqual(['s#n1']);
  });

  test('between changes in a rendered document should be each changed block', () => {
    const block = (from: number, isChanged: boolean): PaneItem => ({
      kind: 'block',
      id: `m#b${from}`,
      path: 'm',
      from,
      to: from,
      changed: isChanged,
      text: `Block ${from}`,
    });
    expect(
      jumpTargets([head('m'), block(1, true), block(2, false), block(3, true)], 'change', new Set(), new Set()),
    ).toEqual(['m#b1', 'm#b3']);
  });

  test('between comments should be each line a thread starts on, and a file not come yet only with threads', () => {
    expect(jumpTargets(items, 'comment', new Set(['a#c3', 'b#a1']), new Set(['d']))).toEqual([
      'a#c3',
      'b#a1',
      'd#pending',
    ]);
  });
});

describe('the next place', () => {
  const targets = ['a#r2', 'a#a4', 'b#a1'];

  test.each<[string, number, boolean, boolean, string | null]>([
    ['after the last reached should be the next', 2, false, false, 'a#a4'],
    ['from where the pane begins, on a target, should be that one', 2, false, true, 'a#r2'],
    ['going back should be the one before', 5, true, false, 'a#r2'],
    ['past the last should be none', 7, false, false, null],
    ['back before the first should be none', 2, true, false, null],
  ])('%s', (_, from, back, inclusive, want) => {
    expect(nextTarget(indexOf, targets, from, back, inclusive)).toBe(want);
  });

  test('a target gone from the items should be passed over', () => {
    expect(nextTarget(indexOf, ['gone', 'b#a1'], 0, false, false)).toBe('b#a1');
  });
});
