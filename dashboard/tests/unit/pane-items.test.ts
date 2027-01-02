import { describe, expect, test } from 'vitest';
import {
  columnRows,
  flatRows,
  keptPaneItems,
  paneItems,
  placesOf,
  type PaneFile,
} from '../../src/lib/reviews/canvas/pane-items';

const patch = '--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n';
const text = 'one\nTWO\nthree\n';
const loaded: PaneFile = { path: 'a.rs', patch, text, loaded: true, changed: 2 };

describe('the pane items', () => {
  test('of a file not come yet should be its head, one item for its lines, and a gap', () => {
    const items = paneItems([{ ...loaded, text: null, loaded: false }], 'unified');
    expect(items.map((i) => i.kind)).toEqual(['head', 'pending', 'gap']);
    expect(items[1]).toMatchObject({ lines: 4 });
  });

  test('of a file whose patch is not asked for yet should stand for the lines it changes', () => {
    const items = paneItems([{ ...loaded, patch: null }], 'unified');
    expect(items.map((i) => i.kind)).toEqual(['head', 'pending', 'gap']);
    expect(items[1]).toMatchObject({ lines: 2 });
  });

  test('unified should hold every row of the diff, removed ones too', () => {
    const items = paneItems([loaded], 'unified');
    expect(items.flatMap((i) => (i.kind === 'row' ? [`${i.row.kind}:${i.row.text}`] : []))).toEqual([
      'context:one',
      'removed:two',
      'added:TWO',
      'context:three',
    ]);
  });

  describe('split', () => {
    const items = paneItems([loaded], 'split');
    const sides = items.flatMap((i) =>
      i.kind === 'pair'
        ? [[i.id, i.old && `${i.old.row.kind}:${i.old.row.text}`, i.new && `${i.new.row.kind}:${i.new.row.text}`]]
        : [],
    );

    test('should hold a row for each pair of lines, old at the left, new at the right', () => {
      expect(sides).toEqual([
        ['a.rs#n1', 'context:one', 'context:one'],
        ['a.rs#n2', 'removed:two', 'added:TWO'],
        ['a.rs#n3', 'context:three', 'context:three'],
      ]);
    });

    test('should give each line its side’s number only, its column, and for an unchanged line the other side’s', () => {
      const [pair] = items.filter((i) => i.kind === 'pair');
      expect(pair.kind === 'pair' && [pair.old, pair.new]).toEqual([
        {
          kind: 'row',
          id: 'a.rs#n1<old',
          path: 'a.rs',
          column: 'old',
          twin: 1,
          row: { kind: 'context', old: 1, new: null, text: 'one' },
        },
        {
          kind: 'row',
          id: 'a.rs#n1>new',
          path: 'a.rs',
          column: 'new',
          twin: 1,
          row: { kind: 'context', old: null, new: 1, text: 'one' },
        },
      ]);
    });

    test('a line removed with nothing added beside it should have no new side, and be named by its old number', () => {
      const removedOnly = { ...loaded, patch: '--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,1 @@\n one\n-two\n', text: 'one\n' };
      const pair = paneItems([removedOnly], 'split').find((i) => i.kind === 'pair' && i.new === null);
      expect(pair).toMatchObject({
        id: 'a.rs#o2-',
        old: { column: 'old', twin: null, row: { kind: 'removed', old: 2 } },
      });
    });

    test('flat, should list each pair’s lines in its place, old first; by column, one side’s', () => {
      const ids = (list: ReturnType<typeof paneItems>) => list.map((i) => i.id);
      expect(ids(flatRows(items))).toEqual([
        'a.rs#head',
        'a.rs#n1<old',
        'a.rs#n1>new',
        'a.rs#n2<old',
        'a.rs#n2>new',
        'a.rs#n3<old',
        'a.rs#n3>new',
        'a.rs#gap',
      ]);
      expect(ids(columnRows(items, 'new'))).toEqual([
        'a.rs#head',
        'a.rs#n1>new',
        'a.rs#n2>new',
        'a.rs#n3>new',
        'a.rs#gap',
      ]);
    });

    test('should place each line in its pair, and every other item in itself', () => {
      const places = placesOf(items);
      expect([places.get('a.rs#n2<old'), places.get('a.rs#n2>new'), places.get('a.rs#head')]).toEqual([
        'a.rs#n2',
        'a.rs#n2',
        'a.rs#head',
      ]);
    });
  });

  test.each([
    ['an image', 'image', true],
    ['another binary file', 'other', false],
  ] as const)('of %s should be its head, one item for it, and a gap, in any layout', (_, binary, image) => {
    for (const layout of ['unified', 'split', 'final'] as const) {
      const items = paneItems([{ ...loaded, patch: null, text: null, loaded: false, binary }], layout);
      expect(items.map((i) => i.kind)).toEqual(['head', 'binary', 'gap']);
      expect(items[1]).toMatchObject({ id: 'a.rs#binary', image });
    }
  });

  describe('kept', () => {
    const other: PaneFile = { ...loaded, path: 'b.rs' };

    test('should be the same objects for a file that didn’t change, new ones for one that did', () => {
      const itemsOf = keptPaneItems();
      const first = itemsOf([loaded, { ...other, loaded: false, text: null }], 'unified', new Map());
      const then = itemsOf([{ ...loaded }, other], 'unified', new Map());
      expect(then[0]).toBe(first[0]);
      expect(then.find((i) => i.path === 'b.rs' && i.kind === 'row')).toBeDefined();
      expect(first.find((i) => i.path === 'b.rs' && i.kind === 'row')).toBeUndefined();
    });

    test('should be made again for a fold opened or another layout', () => {
      const itemsOf = keptPaneItems();
      const first = itemsOf([loaded], 'unified', new Map());
      expect(itemsOf([loaded], 'split', new Map())[1]).not.toBe(first[1]);
      expect(itemsOf([loaded], 'unified', new Map([['a.rs', new Set([1])]]))[0]).not.toBe(first[0]);
    });

    test('should hold what paneItems holds', () => {
      expect(keptPaneItems()([loaded, other], 'unified', new Map())).toEqual(paneItems([loaded, other], 'unified'));
    });
  });

  test('final should hold the file as it is after the change', () => {
    const items = paneItems([loaded], 'final');
    expect(items.flatMap((i) => (i.kind === 'row' ? [i.row.text] : []))).toEqual(['one', 'TWO', 'three']);
  });

  describe('a file with unchanged lines around its change', () => {
    const long = {
      ...loaded,
      patch: '--- a/a.rs\n+++ b/a.rs\n@@ -5,3 +5,3 @@\n e\n-f\n+F\n g\n',
      text: 'a\nb\nc\nd\ne\nF\ng\nh\n',
    };
    const kinds = (items: ReturnType<typeof paneItems>) =>
      items.map((i) => (i.kind === 'row' ? i.row.text : i.kind === 'fold' ? `fold${i.fold.count}` : i.kind));

    test('should fold them', () => {
      expect(kinds(paneItems([long], 'unified'))).toEqual(['head', 'fold4', 'e', 'f', 'F', 'g', 'fold1', 'gap']);
    });

    test('with a fold open should show its lines, the other folds staying', () => {
      const items = paneItems([long], 'unified', new Map([['a.rs', new Set([1])]]));
      expect(kinds(items)).toEqual(['head', 'a', 'b', 'c', 'd', 'e', 'f', 'F', 'g', 'fold1', 'gap']);
    });

    test('with another file’s fold open should keep its own folded', () => {
      expect(kinds(paneItems([long], 'unified', new Map([['b.rs', new Set([1])]])))[1]).toBe('fold4');
    });
  });

  test('of a file shown rendered should be its head, a block for each of its blocks, and a gap', () => {
    const doc = {
      path: 'a.md',
      patch: '--- a/a.md\n+++ b/a.md\n@@ -1,4 +1,4 @@\n # Title\n \n-old\n+new\n \n',
      text: '# Title\n\nnew\n\n',
      loaded: true,
      changed: 2,
      blocks: [
        { from: 1, to: 1, text: 'Title' },
        { from: 3, to: 3, text: 'New words' },
      ],
    };
    expect(paneItems([doc], 'unified')).toEqual([
      { kind: 'head', id: 'a.md#head', path: 'a.md' },
      { kind: 'block', id: 'a.md#b1', path: 'a.md', from: 1, to: 1, changed: false, text: 'Title' },
      { kind: 'block', id: 'a.md#b3', path: 'a.md', from: 3, to: 3, changed: true, text: 'New words' },
      { kind: 'gap', id: 'a.md#gap', path: 'a.md' },
    ]);
  });

  test('ids should stay the same when the file comes, and differ between a line removed and the one added there', () => {
    const before = paneItems([{ ...loaded, text: null, loaded: false }], 'unified').map((i) => i.id);
    const after = paneItems([loaded], 'unified').map((i) => i.id);
    expect(after[0]).toBe(before[0]);
    expect(after.at(-1)).toBe(before.at(-1));
    expect(new Set(after).size).toBe(after.length);
  });
});
