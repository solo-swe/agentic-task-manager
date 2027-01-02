import { describe, expect, test } from 'vitest';
import { stickyHead } from '../../src/lib/reviews/canvas/pane-draw';
import type { PaneItem } from '../../src/lib/reviews/canvas/pane-items';
import type { PaneMetrics } from '../../src/lib/reviews/canvas/pane-metrics';
import type { PlacedItem } from '../../src/lib/reviews/canvas/pane-viewport';

const m = { headHeight: 36 } as PaneMetrics;
const head = (path: string): PaneItem => ({ kind: 'head', id: `${path}#head`, path });
const row = (path: string, n: number): PaneItem => ({
  kind: 'row',
  id: `${path}#n${n}`,
  path,
  row: { kind: 'context', old: n, new: n, text: '' },
});
const at = (item: PaneItem, top: number, height = 20): PlacedItem => ({ item, top, height });

describe('the head kept at the pane top', () => {
  test('with a file’s own head at the top should be none', () => {
    expect(stickyHead([at(head('a'), 0, 36), at(row('a', 1), 36)], m)).toBeNull();
  });

  test('with a file’s rows at the top, its head gone above, should be its head at the top', () => {
    expect(stickyHead([at(row('a', 5), -10), at(row('a', 6), 10)], m)).toEqual({ path: 'a', top: 0 });
  });

  test('with the next file’s head coming to the top should be pushed up by it', () => {
    expect(stickyHead([at(row('a', 9), -10), at(head('b'), 20, 36)], m)).toEqual({ path: 'a', top: -16 });
  });

  test('with nothing shown should be none', () => {
    expect(stickyHead([], m)).toBeNull();
  });
});
