import { describe, expect, test } from 'vitest';
import type { PaneItem } from '../../src/lib/reviews/canvas/pane-items';
import { PaneViewport } from '../../src/lib/reviews/canvas/pane-viewport';

const gapsOf = (n: number): PaneItem[] =>
  Array.from({ length: n }, (_, i) => ({ kind: 'gap', id: `i${i}`, path: 'a' }) as const);

const viewport = (heights: number[], paneHeight = 100) => new PaneViewport(gapsOf(heights.length), heights, paneHeight);

describe('a pane viewport', () => {
  test('new should show the first item at the top', () => {
    const v = viewport([50, 50, 50, 50]);
    expect(v.visible().map((p) => [p.item.id, p.top])).toEqual([
      ['i0', 0],
      ['i1', 50],
    ]);
  });

  describe('an item changing height', () => {
    test('above the place should grow upward, the place and what is below staying put', () => {
      const v = viewport([50, 50, 50, 50, 50]);
      v.show('i2', 0);
      v.setHeight('i1', 300);
      expect(v.topOf('i2')).toBe(0);
      expect(v.topOf('i3')).toBe(50);
      expect(v.topOf('i1')).toBe(-300);
    });

    test('below the place should grow downward, the place staying put', () => {
      const v = viewport([50, 50, 50, 50, 50]);
      v.show('i1', 0);
      v.setHeight('i2', 300);
      expect(v.topOf('i1')).toBe(0);
      expect(v.topOf('i3')).toBe(350);
    });

    test('the place itself should keep its top', () => {
      const v = viewport([50, 50, 50, 50, 50, 50, 50, 50]);
      v.show('i2', -20);
      v.setHeight('i2', 10);
      expect(v.topOf('i2')).toBe(-20);
    });

    test('at the end, shrinking so the pane would show past the last item, should bring the last item to the bottom', () => {
      const v = viewport([50, 50, 50, 50]);
      v.show('i2', 0);
      v.setHeight('i3', 10);
      expect(v.topOf('i3')! + 10).toBe(100);
    });
  });

  describe('a scroll', () => {
    test('should move every item by as much, and the place to the item now at the top', () => {
      const v = viewport([50, 50, 50, 50, 50]);
      v.scrollBy(70);
      expect(v.topOf('i1')).toBe(-20);
      expect(v.place).toEqual({ id: 'i1', top: -20 });
    });

    test('then a height changing in an item scrolled past should not move what is shown', () => {
      const v = viewport([50, 50, 50, 50, 50, 50]);
      v.show('i0', 0);
      v.scrollBy(160);
      const shown = v.visible().map((p) => [p.item.id, p.top]);
      v.setHeight('i1', 400);
      expect(v.visible().map((p) => [p.item.id, p.top])).toEqual(shown);
    });

    test('past the start should stop with the first item at the top', () => {
      const v = viewport([50, 50, 50]);
      v.scrollBy(-500);
      expect(v.topOf('i0')).toBe(0);
    });

    test('past the end should stop with the last item at the bottom', () => {
      const v = viewport([50, 50, 50]);
      v.scrollBy(500);
      expect(v.topOf('i2')).toBe(50);
    });

    test('of items shorter than the pane should leave the first at the top', () => {
      const v = viewport([20, 20]);
      v.scrollBy(30);
      expect(v.topOf('i0')).toBe(0);
    });
  });

  test('an item shown should stand where asked', () => {
    const v = viewport([50, 50, 50, 50, 50]);
    v.show('i3', 25);
    expect(v.topOf('i3')).toBe(25);
    expect(v.place).toEqual({ id: 'i3', top: 25 });
  });

  test('an item held should become the place where it is', () => {
    const v = viewport([50, 50, 50, 50, 50]);
    v.hold('i1');
    v.setHeight('i0', 500);
    expect(v.topOf('i1')).toBe(50);
  });

  describe('new items', () => {
    test('with the place among them should keep it where it was', () => {
      const v = viewport([50, 50, 50, 50]);
      v.show('i2', 10);
      v.setItems(gapsOf(5), [50, 80, 50, 50, 50]);
      expect(v.topOf('i2')).toBe(10);
    });

    test('without the place should put it on the item now at its index', () => {
      const v = viewport([50, 50, 50, 50]);
      v.show('i2', 10);
      v.setItems(
        gapsOf(4).map((item) => ({ ...item, id: `x${item.id}` })),
        [50, 50, 50, 50],
      );
      expect(v.place.id).toBe('xi2');
    });
  });

  describe('an item held from the one before it', () => {
    test('with the next item in the pane should keep the next item where it is as the one before grows', () => {
      const v = viewport([50, 50, 50, 50, 50, 50], 120);
      v.scrollBy(50);
      v.holdAfter('i1');
      v.setHeight('i1', 250);
      expect([v.place.id, v.topOf('i2')]).toEqual(['i2', 50]);
    });

    test('with the next item below the pane should keep the item itself, growing downward', () => {
      const v = viewport([50, 50, 50, 50, 50, 50], 120);
      v.holdAfter('i2');
      v.setHeight('i2', 250);
      expect([v.place.id, v.topOf('i2')]).toEqual(['i2', 100]);
    });

    test('as the last item should keep the item itself', () => {
      const v = viewport([50, 50, 50], 300);
      v.holdAfter('i2');
      expect(v.place.id).toBe('i2');
    });

    test('that is not there should keep the place', () => {
      const v = viewport([50, 50, 50]);
      v.holdAfter('gone');
      expect(v.place).toEqual({ id: 'i0', top: 0 });
    });
  });

  describe('the item at a height', () => {
    test.each([
      ['inside an item', 60, 'i1', 50],
      ['on an item’s top edge', 100, 'i2', 100],
      ['above every item', -40, 'i0', 0],
      ['below every item', 900, 'i3', 150],
    ])('%s should be that item, placed', (_, y, id, top) => {
      const v = viewport([50, 50, 50, 50], 300);
      expect(v.at(y)).toMatchObject({ item: { id }, top, height: 50 });
    });

    test('with no items should be none', () => {
      expect(viewport([]).at(10)).toBeNull();
    });
  });

  test('its scroll bar should say how far down it is of all', () => {
    const v = viewport([50, 50, 50, 50]);
    v.scrollBy(60);
    expect(v.scrolled()).toEqual({ above: 60, total: 200 });
  });
});
