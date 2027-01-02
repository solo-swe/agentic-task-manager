import { describe, expect, test } from 'vitest';
import type { UnifiedRow } from '../../src/lib/reviews/diff';
import type { PaneItem, RowItem } from '../../src/lib/reviews/canvas/pane-items';
import { jumpTargets, nextTarget, runStarts, type JumpTarget } from '../../src/lib/reviews/canvas/pane-jump';

const head = (path: string): PaneItem => ({ kind: 'head', id: `${path}#head`, path });
const row = (path: string, id: string, kind: UnifiedRow['kind']): RowItem => ({
  kind: 'row',
  id: `${path}#${id}`,
  path,
  row: { kind, old: 1, new: 1, text: id },
});
const pending = (path: string): PaneItem => ({ kind: 'pending', id: `${path}#pending`, path, lines: 3 });
const block = (from: number, to: number, isChanged: boolean): PaneItem => ({
  kind: 'block',
  id: `m#b${from}`,
  path: 'm',
  from,
  to,
  changed: isChanged,
  text: `Block ${from}`,
});
const at = (id: string, line = 0): JumpTarget => ({ id, line });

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
      at('a#r2'),
      at('a#a4'),
      at('b#a1'),
      at('c#pending'),
      at('d#pending'),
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
    expect(jumpTargets([head('s'), same, pair], 'change', new Set(), new Set())).toEqual([at('s#n1')]);
  });

  test('between changes in rendered blocks should be each changed block, when none says where its changes are', () => {
    expect(
      jumpTargets(
        [head('m'), block(1, 1, true), block(2, 2, false), block(3, 3, true)],
        'change',
        new Set(),
        new Set(),
      ),
    ).toEqual([at('m#b1'), at('m#b3')]);
  });

  test('between changes in a whole rendered document should be the first line of each of its changes', () => {
    const changesIn = (b: Extract<PaneItem, { kind: 'block' }>) => (b.from === 1 ? [39, 119, 199] : []);
    expect(jumpTargets([head('m'), block(1, 240, true), head('n')], 'change', new Set(), new Set(), changesIn)).toEqual(
      [at('m#b1', 39), at('m#b1', 119), at('m#b1', 199)],
    );
  });

  test('a document unchanged should give no place, whatever lines are asked of it', () => {
    expect(jumpTargets([head('m'), block(1, 240, false)], 'change', new Set(), new Set(), () => [5])).toEqual([]);
  });

  test('between comments should be each line a thread starts on, and a file not come yet only with threads', () => {
    expect(jumpTargets(items, 'comment', new Set(['a#c3', 'b#a1']), new Set(['d']))).toEqual([
      at('a#c3'),
      at('b#a1'),
      at('d#pending'),
    ]);
  });
});

describe('the first line of each run of changed lines', () => {
  test.each<[string, number[], number[]]>([
    ['none should give none', [], []],
    ['one line should be its own run', [7], [7]],
    ['lines next to each other should be one run', [4, 5, 6], [4]],
    ['a blank line between should keep one run', [39, 41], [39]],
    ['more than one line between should start another run', [39, 42, 119], [39, 42, 119]],
    ['lines in any order should be sorted first', [119, 39, 40], [39, 119]],
  ])('%s', (_, lines, want) => {
    expect(runStarts(lines)).toEqual(want);
  });
});

describe('the next place', () => {
  const targets = [at('a#r2'), at('a#a4'), at('b#a1')];

  test.each<[string, number, boolean, boolean, string | null]>([
    ['after the last reached should be the next', 2, false, false, 'a#a4'],
    ['from where the pane begins, on a target, should be that one', 2, false, true, 'a#r2'],
    ['going back should be the one before', 5, true, false, 'a#r2'],
    ['past the last should be none', 7, false, false, null],
    ['back before the first should be none', 2, true, false, null],
  ])('%s', (_, from, back, inclusive, want) => {
    expect(nextTarget(indexOf, targets, { at: from, line: 0 }, back, inclusive)?.id ?? null).toBe(want);
  });

  test('a target gone from the items should be passed over', () => {
    expect(nextTarget(indexOf, [at('gone'), at('b#a1')], { at: 0, line: 0 }, false, false)).toEqual(at('b#a1'));
  });

  test('in a document, the next and the one before should go by line', () => {
    const doc: PaneItem[] = [head('m'), block(1, 240, true), head('n')];
    const inDoc = new Map(doc.map((item, i) => [item.id, i]));
    const changes = [at('m#b1', 39), at('m#b1', 119), at('m#b1', 199), at('n#head')];
    expect(nextTarget(inDoc, changes, { at: 1, line: 39 }, false, false)).toEqual(at('m#b1', 119));
    expect(nextTarget(inDoc, changes, { at: 1, line: 119 }, true, false)).toEqual(at('m#b1', 39));
    expect(nextTarget(inDoc, changes, { at: 1, line: 199 }, false, false)).toEqual(at('n#head'));
    expect(nextTarget(inDoc, changes, { at: 1, line: 100 }, false, true)).toEqual(at('m#b1', 119));
  });
});
