import { describe, expect, test } from 'vitest';
import type { UnifiedRow } from '../../src/lib/reviews/diff';
import type { PaneItem } from '../../src/lib/reviews/canvas/pane-items';
import { itemLabel, rowsText, scrollToSee, stepStop } from '../../src/lib/reviews/canvas/pane-access';

const head = (path: string): PaneItem => ({ kind: 'head', id: `${path}#head`, path });
const row = (path: string, id: string, r: UnifiedRow): Extract<PaneItem, { kind: 'row' }> => ({
  kind: 'row',
  id: `${path}#${id}`,
  path,
  row: r,
});
const context = (n: number, text = `c${n}`) => row('a', `n${n}`, { kind: 'context', old: n + 1, new: n, text });
const added = (n: number) => row('a', `n${n}`, { kind: 'added', old: null, new: n, text: `a${n}` });
const removed = (n: number) => row('a', `o${n}-`, { kind: 'removed', old: n, new: null, text: `r${n}` });
const fold = (count: number): PaneItem => ({
  kind: 'fold',
  id: `a#fold${count}`,
  path: 'a',
  fold: { oldFrom: 4, newFrom: 4, count },
});
const gap: PaneItem = { kind: 'gap', id: 'a#gap', path: 'a' };
const block: PaneItem = { kind: 'block', id: 'a#block0', path: 'a', from: 0, to: 2, changed: false, text: 'Title' };

describe('what a screen reader is told of an item', () => {
  test.each<[string, PaneItem, string | null]>([
    ['an added line, its new number', added(3), 'line 3 added: a3'],
    ['a removed line, its old number', removed(2), 'line 2 removed: r2'],
    ['an unchanged line, its new number', context(5), 'line 5: c5'],
    ['a blank line', context(5, '  '), 'line 5: blank'],
    ['a head, the file', head('src/x.rs'), 'src/x.rs'],
    ['a fold of one line', fold(1), '1 line unchanged, folded'],
    ['a fold of many', fold(7), '7 lines unchanged, folded'],
    ['a file not come yet', { kind: 'pending', id: 'a#pending', path: 'a', lines: 3 }, 'a loading'],
    ['an image', { kind: 'binary', id: 'i#binary', path: 'i.png', image: true }, 'i.png: an image, before and after'],
    [
      'another binary file',
      { kind: 'binary', id: 'b#binary', path: 'b.bin', image: false },
      'b.bin: a binary file, not shown',
    ],
    ['a gap, nothing', gap, null],
    ['a rendered block, nothing: its own DOM is read', block, null],
  ])('%s', (_, item, label) => {
    expect(itemLabel(item)).toBe(label);
  });
});

describe('the line cursor', () => {
  const items: PaneItem[] = [head('a'), context(1), gap, block, fold(3), added(4)];

  test.each<[string, string | null, number, string | null]>([
    ['with none should go to the first stop', null, 1, 'a#head'],
    ['from a gone item should go to the first stop', 'a#gone', 1, 'a#head'],
    ['down should go to the next stop', 'a#head', 1, 'a#n1'],
    ['down should pass over a gap and a block', 'a#n1', 1, 'a#fold3'],
    ['up should pass over them too', 'a#fold3', -1, 'a#n1'],
    ['up at the first should stay', 'a#head', -1, 'a#head'],
    ['down at the last should stay', 'a#n4', 1, 'a#n4'],
    ['a page down should stop at the last', 'a#head', 10, 'a#n4'],
  ])('%s', (_, from, by, to) => {
    expect(stepStop(items, from, by)).toBe(to);
  });

  test('with no stops should go nowhere', () => {
    expect(stepStop([gap], null, 1)).toBeNull();
  });
});

describe('an item kept in sight', () => {
  test.each<[string, number, number, number]>([
    ['seen whole should scroll nothing', 100, 20, 0],
    ['under the sticky head should scroll up to below it', 20, 20, -16],
    ['above the pane should scroll up to below the head', -50, 20, -86],
    ['below the bottom should scroll down by what is past it', 390, 20, 10],
    ['taller than the pane below the head should show its top below the head', 450, 800, 450 - 36],
  ])('%s', (_, top, height, by) => {
    expect(scrollToSee(top, height, 400, 36)).toBe(by);
  });
});

test('rows picked should copy as the file has them, a line each', () => {
  expect(rowsText([context(1, '\tx = 1'), added(2)])).toBe('\tx = 1\na2');
});
