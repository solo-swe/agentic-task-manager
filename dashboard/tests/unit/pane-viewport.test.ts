import { describe, expect, test } from 'vitest';
import { paneItems, type PaneFile, type PaneItem, type PaneLayout } from '../../src/lib/reviews/canvas/pane-items';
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

    test('with the place’s file gone from the review should put it on the item now at its index', () => {
      const v = viewport([50, 50, 50, 50]);
      v.show('i2', 10);
      v.setItems(
        gapsOf(4).map((item) => ({ ...item, id: `x${item.id}`, path: 'b' })),
        [50, 50, 50, 50],
      );
      expect(v.place.id).toBe('xi2');
    });
  });

  describe('the place’s own item changing height', () => {
    test('with its top above the pane should grow upward, what is below it staying', () => {
      const v = viewport([50, 50, 50, 50, 50, 50], 100);
      v.scrollBy(70);
      expect(v.place).toEqual({ id: 'i1', top: -20 });
      v.setItems(gapsOf(6), [50, 250, 50, 50, 50, 50]);
      expect([v.topOf('i1'), v.topOf('i2')]).toEqual([-220, 30]);
    });

    test('with its top in the pane should grow downward', () => {
      const v = viewport([50, 50, 50, 50, 50, 50], 100);
      v.show('i1', 10);
      v.setItems(gapsOf(6), [50, 250, 50, 50, 50, 50]);
      expect([v.topOf('i1'), v.topOf('i2')]).toEqual([10, 260]);
    });

    test('shrinking with its top above the pane should keep its bottom too', () => {
      const v = viewport([50, 250, 50, 50, 50, 50], 100);
      v.scrollBy(200);
      v.setItems(gapsOf(6), [50, 100, 50, 50, 50, 50]);
      expect(v.topOf('i2')).toBe(100);
    });
  });

  describe('what the reader reads, through new items', () => {
    const lines = (n: number, changed: number) =>
      Array.from({ length: n }, (_, i) => (i + 1 === changed ? `new ${i + 1}` : `l${i + 1}`)).join('\n') + '\n';
    const changedAt = (path: string): PaneFile => ({
      path,
      patch: `--- a/${path}\n+++ b/${path}\n@@ -148,7 +148,7 @@\n l148\n l149\n l150\n-old 151\n+new 151\n l152\n l153\n l154\n`,
      text: lines(300, 151),
      loaded: true,
      changed: 2,
    });
    const files = [changedAt('a.rs'), changedAt('b.rs'), changedAt('c.rs')];
    const bComing = [files[0], { ...files[1], loaded: false, text: null }, files[2]];
    const shown = (layout: PaneLayout, list = files) => {
      const items = paneItems(list, layout);
      return [items, items.map(() => 20)] as const;
    };
    const opened = (layout: PaneLayout, list = files) => new PaneViewport(...shown(layout, list), 100);

    test.each([
      ['a line', 'b.rs#n150', 'b.rs#n150'],
      ['a removed line', 'b.rs#o151-', 'b.rs#n150'],
      ['a fold', 'b.rs#fold1', 'b.rs#n1'],
      ['a file’s head', 'b.rs#head', 'b.rs#head'],
    ])('at the top, %s, switched to Final should be that line of the same file, where it was', (_, at, then) => {
      const v = opened('unified');
      v.show(at, 40);
      v.setItems(...shown('final'));
      expect(v.place).toEqual({ id: then, top: 40 });
    });

    test.each([
      ['a line', 'b.rs#n150', 'b.rs#n150'],
      ['a removed line', 'b.rs#o151-', 'b.rs#n151'],
      ['the line added', 'b.rs#n151', 'b.rs#n151'],
      ['a fold', 'b.rs#fold1', 'b.rs#fold1'],
    ])('at the top, %s, switched to Split and back should be the same line, where it was', (_, at, then) => {
      const v = opened('unified');
      v.show(at, 40);
      v.setItems(...shown('split'));
      expect(v.place).toEqual({ id: then, top: 40 });
      v.setItems(...shown('unified'));
      expect(v.place).toEqual({ id: at, top: 40 });
    });

    test('at the top, a file’s gap, switched to Final should stay on its gap', () => {
      const v = opened('unified');
      v.show('a.rs#gap', 40);
      v.setItems(...shown('final'));
      expect(v.place.id).toBe('a.rs#gap');
    });

    test('at the top, a file not come yet, when it comes should be its first line, or the fold holding it', () => {
      const v = opened('final', bComing);
      v.show('b.rs#pending', 40);
      v.setItems(...shown('final'));
      expect(v.place).toEqual({ id: 'b.rs#n1', top: 40 });
      v.setItems(...shown('unified', bComing));
      v.setItems(...shown('unified'));
      expect(v.place).toEqual({ id: 'b.rs#fold1', top: 40 });
    });

    test('in Final, a line folded in Unified should be the fold holding it', () => {
      const v = opened('final');
      v.show('b.rs#n10', 40);
      v.setItems(...shown('unified'));
      expect(v.place).toEqual({ id: 'b.rs#fold1', top: 40 });
    });

    test('whose file’s rows go for a while should be found again when they come back', () => {
      const v = opened('unified');
      v.show('b.rs#n151', 40);
      v.setItems(...shown('unified', bComing));
      expect(v.place).toEqual({ id: 'b.rs#pending', top: 40 });
      v.setItems(...shown('unified'));
      expect(v.place).toEqual({ id: 'b.rs#n151', top: 40 });
    });

    test('after a scroll should be what is at the top then', () => {
      const v = opened('unified');
      v.show('b.rs#n150', 40);
      v.scrollBy(40);
      v.setItems(...shown('final'));
      expect(v.place).toEqual({ id: 'b.rs#n150', top: 0 });
    });
  });

  describe('a pane made later, reading on from another (a tab shown again)', () => {
    const lines = (n: number) => Array.from({ length: n }, (_, i) => `l${i + 1}`).join('\n') + '\n';
    const file = (path: string, loaded = true): PaneFile => ({
      path,
      patch: `--- a/${path}\n+++ b/${path}\n@@ -1,3 +1,4 @@\n l1\n+added\n l2\n l3\n`,
      text: loaded ? lines(40) : null,
      loaded,
      changed: 1,
    });
    const shown = (list: PaneFile[]) => {
      const items = paneItems(list, 'final');
      return [items, items.map(() => 20)] as const;
    };
    const full = [file('a.rs'), file('b.rs'), file('c.rs')];
    const left = () => {
      const v = new PaneViewport(...shown(full), 100);
      v.show('b.rs#n20', 30);
      return v.readingNow!;
    };

    test('with its items there should be at the line it was left at, where it was', () => {
      const v = new PaneViewport([], [], 100);
      v.readFrom(left());
      v.setItems(...shown(full));
      expect(v.place).toEqual({ id: 'b.rs#n20', top: 30 });
    });

    test('before any item is there should keep the line until they come', () => {
      const v = new PaneViewport([], [], 100);
      v.readFrom(left());
      v.setItems([], []);
      v.setItems(...shown(full));
      expect(v.place).toEqual({ id: 'b.rs#n20', top: 30 });
    });

    test('with its file not come yet should be at the file until it comes, then at the line', () => {
      const v = new PaneViewport(...shown([full[0], file('b.rs', false), full[2]]), 100);
      v.readFrom(left());
      expect(v.place).toEqual({ id: 'b.rs#pending', top: 30 });
      v.setItems(...shown(full));
      expect(v.place).toEqual({ id: 'b.rs#n20', top: 30 });
    });

    test('with its file gone from the review should be at an item of the review, and read from there', () => {
      const v = new PaneViewport([], [], 100);
      v.readFrom(left());
      v.setItems(...shown([full[0], full[2]]));
      expect(v.place.id).not.toBe('');
      expect(v.readingNow?.path).not.toBe('b.rs');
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
